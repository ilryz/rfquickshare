#![windows_subsystem = "windows"]
mod backend;
mod dock;
mod i18n;
mod ipc;
mod look;
mod native;
mod pack;
mod panel;
mod receive;
mod runtime;
mod view;

use anyhow::Result;
use futures::{StreamExt, channel::mpsc};
use gpui_kit::*;
use panel::{Msg, Panel};
use std::time::Duration;

fn launch_error(error: &str) {
    let mut args = std::env::args().skip(1);
    let lang = args.find(|s| s == "--lang").and_then(|_| args.next());
    let title = i18n::Language::resolve(lang.as_deref()).text(i18n::Key::LaunchFailed);
    native::error(&format!("{title}\n\n{error}"));
}

fn run() -> Result<()> {
    let launch = ipc::parse(std::env::args().skip(1), std::io::stdin().lock())?;
    let dir = ipc::profile()?;
    let (tx, mut rx) = mpsc::unbounded();
    let relay = tx.clone();
    if !ipc::own(&dir, &launch, move |l| {
        let _ = relay.unbounded_send(Msg::Launch(l));
    })? {
        return Ok(());
    }
    // Load before the first frame. Watch only in the owner, off the UI thread.
    if let Some(watch) = look::Watch::new() {
        watch.start(tx.clone());
    }
    let always = receive::load(&dir);
    // Only the owner cleans its previous incomplete outgoing jobs.
    if let Ok(entries) = std::fs::read_dir(dir.join("scratch")) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("out-")
                && entry.file_type().is_ok_and(|f| f.is_dir())
            {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    let _ = tx.unbounded_send(Msg::Launch(launch));
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(native::WIDTH), px(native::COMPACT)),
                ))),
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_resizable: false,
                is_minimizable: false,
                is_movable: false,
                inactive_frame_interval: None,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            };
            let win = cx.open_window_sync(opts, move |w, cx| {
                w.set_window_title("Quick Share");
                native::set_icons(w);
                cx.new(|cx| Panel::new(dir, always, tx, w, cx))
            });
            let win = match win {
                Ok(win) => win,
                Err(e) => {
                    launch_error(&e.to_string());
                    cx.quit();
                    return;
                }
            };
            cx.spawn(async move |cx| {
                while let Some(m) = rx.next().await {
                    if win.update(cx, |p, w, c| p.event(m, w, c)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if win.update(cx, |p, w, c| p.event(Msg::Tick, w, c)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        });
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        launch_error(&format!("{e:#}"));
    }
}

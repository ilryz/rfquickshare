use crate::{
    backend::*,
    i18n::{Key, Language, NoticeDetail},
    ipc::Launch,
    native, pack, receive,
};
use futures::{StreamExt, channel::mpsc::UnboundedSender};
use gpui_kit::*;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Instant,
};

pub enum Msg {
    Launch(Launch),
    Look(Box<crate::look::Look>),
    Start(u64, Result<Client, String>),
    Remote(u64, Event),
    Packed(u64, Result<pack::Prepared, String>),
    Packing(u64, u64),
    Selected(Pick, Option<Vec<PathBuf>>),
    SavedMode(std::io::Result<()>),
    Hide,
    Tick,
}
#[derive(Clone, Copy)]
pub enum Pick {
    Destination,
}
#[derive(Clone)]
pub enum Action {
    Close,
    Settings,
    Back,
    Receive,
    SetAlways(bool),
    Pick(Pick),
    Clipboard,
    Rescan,
    Qr,
    Peer(String),
    Answer(bool),
    Cancel(String),
    Retry,
    Copy,
    Open(String),
    StopPack,
    Dismiss,
}
pub struct Transfer {
    pub name: String,
    pub done: u64,
    pub total: u64,
    pub outgoing: bool,
    pub pin: Option<String>,
}
pub struct Panel {
    pub tx: UnboundedSender<Msg>,
    pub focus: FocusHandle,
    language: Language,
    pub theme: String,
    pub style: crate::dock::Style,
    pub look: Option<Box<crate::look::Look>>,
    pub glass: crate::dock::Glass,
    pub settings: bool,
    pub hidden: bool,
    pub picking: bool,
    pub anchor: Option<[i32; 4]>,
    pub home: PathBuf,
    pub folder: PathBuf,
    client: Option<Client>,
    starting: bool,
    generation: u64,
    pending: VecDeque<Request>,
    pub peers: BTreeMap<String, String>,
    pub qr: Vec<String>,
    pub show_qr: bool,
    pub receiving: Option<receive::Active>,
    pub always: bool,
    pub switching: bool,
    height: f32,
    pub searching: bool,
    pub offers: VecDeque<Offer>,
    pub transfers: BTreeMap<String, Transfer>,
    pub payload: Payload,
    pub prepared: Option<pack::Prepared>,
    pub packing: Option<Arc<AtomicBool>>,
    pub packed: u64,
    serial: u64,
    pub retry: bool,
    pub message: Option<(Key, Option<NoticeDetail>)>,
    pub failed: bool,
    pub received: Option<String>,
    pub arrived: Option<PathBuf>,
    staging: HashMap<String, PathBuf>,
    destinations: HashMap<String, PathBuf>,
}

impl Panel {
    pub fn new(
        home: PathBuf,
        always: bool,
        tx: UnboundedSender<Msg>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let folder = std::fs::read_to_string(home.join("destination"))
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(dirs::download_dir)
            .unwrap_or_else(|| home.join("Downloads"));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let close = tx.clone();
        window.on_window_should_close(cx, move |_, _| {
            let _ = close.unbounded_send(Msg::Hide);
            false
        });
        cx.observe_window_activation(window, |this, win, cx| {
            if !win.is_window_active()
                && !this.picking
                && !this.hidden
                && (this.anchor.is_some() || this.style.placement.source.is_some())
                && this.offers.is_empty()
            {
                this.hide(win, cx);
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.glass.close();
            let wait = this.stop();
            async move {
                if let Some(done) = wait {
                    let _ = done.await;
                }
            }
        })
        .detach();
        Self {
            tx,
            focus,
            home,
            folder,
            language: Language::from_tag("en"),
            theme: "system".into(),
            style: Default::default(),
            look: None,
            glass: Default::default(),
            settings: false,
            hidden: true,
            picking: false,
            anchor: None,
            client: None,
            starting: false,
            generation: 0,
            pending: VecDeque::new(),
            peers: BTreeMap::new(),
            qr: vec![],
            show_qr: false,
            receiving: None,
            always,
            switching: false,
            height: native::COMPACT,
            searching: false,
            offers: VecDeque::new(),
            transfers: BTreeMap::new(),
            payload: Payload::default(),
            prepared: None,
            packing: None,
            packed: 0,
            serial: 0,
            retry: false,
            message: None,
            failed: false,
            received: None,
            arrived: None,
            staging: HashMap::new(),
            destinations: HashMap::new(),
        }
    }
    pub fn t(&self, key: Key) -> &'static str {
        self.language.text(key)
    }
    pub fn notice_detail<'a>(&self, detail: &'a NoticeDetail) -> &'a str {
        detail.text(self.language)
    }
    pub fn has_payload(&self) -> bool {
        !self.payload.paths.is_empty() || self.payload.text.is_some()
    }
    pub fn sending(&self) -> bool {
        self.transfers.values().any(|t| t.outgoing)
    }
    pub fn remaining_secs(&self) -> Option<u64> {
        self.receiving.as_ref()?.remaining(Instant::now())
    }

    fn save_mode(&mut self, always: bool) {
        self.always = always;
        self.switching = true;
        let profile = self.home.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.unbounded_send(Msg::SavedMode(receive::save(&profile, always)));
        });
    }

    fn configure_receive(&mut self, always: bool) {
        self.switching = true;
        self.request(Request::Receive {
            folder: self.folder.clone(),
            always,
        });
    }
    fn busy(&self) -> bool {
        self.receiving.is_some()
            || self.switching
            || !self.transfers.is_empty()
            || !self.offers.is_empty()
            || self.packing.is_some()
    }
    fn stop(&mut self) -> Option<futures::channel::oneshot::Receiver<()>> {
        self.generation += 1;
        self.starting = false;
        self.pending.clear();
        self.searching = false;
        self.receiving = None;
        self.switching = false;
        self.offers.clear();
        self.transfers.clear();
        self.destinations.clear();
        self.peers.clear();
        self.qr.clear();
        self.show_qr = false;
        self.client
            .take()
            .map(|c| c.shutdown(std::mem::take(&mut self.staging)))
    }
    fn error(&mut self, key: Key, detail: Option<String>) {
        self.message = Some((key, detail.map(NoticeDetail::Diagnostic)));
        self.failed = true;
    }
    fn clear(&mut self) {
        self.message = None;
        self.failed = false;
        self.received = None;
        self.arrived = None;
    }
    fn request(&mut self, r: Request) {
        if let Some(client) = &mut self.client {
            let mode = matches!(r, Request::Receive { .. } | Request::StopReceiving);
            if let Err(e) = client.enqueue(r) {
                if mode {
                    self.switching = false;
                }
                self.error(Key::HelperUnavailable, Some(e.to_string()))
            }
            return;
        }
        self.pending.push_back(r);
        if self.starting {
            return;
        }
        self.starting = true;
        self.generation += 1;
        let gen_id = self.generation;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = std::env::current_exe()
                .map_err(anyhow::Error::from)
                .and_then(|p| crate::runtime::prepare(&p))
                .and_then(|helper| Client::start(&helper.path));
            match result {
                Ok((client, mut events)) => {
                    if tx.unbounded_send(Msg::Start(gen_id, Ok(client))).is_err() {
                        return;
                    }
                    futures::executor::block_on(async {
                        while let Some(event) = events.next().await {
                            if tx.unbounded_send(Msg::Remote(gen_id, event)).is_err() {
                                break;
                            }
                        }
                    });
                }
                Err(e) => {
                    let _ = tx.unbounded_send(Msg::Start(gen_id, Err(e.to_string())));
                }
            }
        });
    }
    fn discover(&mut self) {
        self.peers.clear();
        self.qr.clear();
        self.show_qr = false;
        self.searching = true;
        self.request(Request::Discover);
    }
    fn end_search(&mut self) {
        if self.searching {
            self.request(Request::StopDiscovery);
        }
        self.searching = false;
        self.peers.clear();
        self.qr.clear();
        self.show_qr = false;
    }
    fn preferred_height(&self) -> f32 {
        // Sending replaces the recipient list with the progress card. Keep the
        // same flyout and bottom edge while the user confirms the PIN.
        if self.transfers.len() == 1 && self.sending() && !self.settings
            && self.offers.is_empty() && self.message.is_none()
        {
            return native::COMPACT;
        }
        if !self.offers.is_empty()
            || !self.transfers.is_empty()
            || self.message.is_some()
            || (self.show_qr && !self.qr.is_empty() && !self.settings)
        {
            native::EXPANDED
        } else {
            native::COMPACT
        }
    }
    pub fn resize(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let height = self.preferred_height();
        if !self.hidden && self.height != height {
            self.height = height;
            native::position(w, cx, self.anchor, self.style.placement, height, false);
        }
    }
    fn show(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.hidden = false;
        self.height = self.preferred_height();
        native::position(w, cx, self.anchor, self.style.placement, self.height, true);
        self.glass.open(w, &self.style, &self.theme, self.look.as_deref());
        self.focus.focus(w, cx);
        cx.notify();
    }
    fn hide(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.hidden = true;
        self.glass.close();
        native::hide(w);
        if !self.sending() {
            self.discard_draft();
        }
        if !self.busy() {
            cx.quit();
        }
    }
    fn discard_draft(&mut self) {
        if let Some(flag) = self.packing.take() {
            flag.store(true, Ordering::Relaxed);
            self.serial += 1;
        }
        self.prepared = None;
        self.payload = Payload::default();
        self.retry = false;
        self.end_search();
    }
    pub fn select(&mut self, paths: Vec<PathBuf>) {
        if self.sending() || self.packing.is_some() {
            self.error(Key::FinishSending, None);
            return;
        }
        self.clear();
        self.settings = false;
        self.retry = false;
        self.payload = Payload {
            paths: paths.clone(),
            text: None,
        };
        self.prepared = None;
        self.packed = 0;
        self.serial += 1;
        let serial = self.serial;
        let stop = Arc::new(AtomicBool::new(false));
        self.packing = Some(stop.clone());
        let scratch = self.home.join("scratch");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = pack::prepare(paths, &scratch, &stop, |n| {
                let _ = tx.unbounded_send(Msg::Packing(serial, n));
            });
            let _ = tx.unbounded_send(Msg::Packed(serial, result.map_err(|e| format!("{e:#}"))));
        });
        self.discover();
    }
    fn pick(&mut self, kind: Pick, cx: &mut Context<Self>) {
        self.picking = true;
        let result = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            let _ = tx.unbounded_send(Msg::Selected(
                kind,
                result.await.ok().and_then(Result::ok).flatten(),
            ));
        })
        .detach();
    }
    pub fn act(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::Close => self.hide(w, cx),
            Action::Settings => self.settings = !self.settings,
            Action::Dismiss => {
                self.clear();
                self.retry = false;
            }
            Action::Back => {
                if self.settings {
                    self.settings = false;
                } else if self.show_qr {
                    self.show_qr = false;
                } else if !self.sending() {
                    self.discard_draft();
                    self.clear();
                }
            }
            Action::Pick(k) => {
                if self.receiving.is_none() && !self.switching && !self.picking {
                    self.pick(k, cx)
                }
            }
            Action::Receive => {
                if !self.switching {
                    if self.receiving.is_some() {
                        self.switching = true;
                        self.request(Request::StopReceiving);
                    } else {
                        self.configure_receive(self.always);
                    }
                }
            }
            Action::SetAlways(always) => {
                if !self.switching && self.always != always {
                    if self.receiving.is_some() {
                        // Keep the current mode until the helper confirms the change.
                        self.configure_receive(always);
                    } else {
                        self.save_mode(always);
                    }
                }
            }
            Action::Clipboard => {
                if self.sending() || self.packing.is_some() {
                    return;
                }
                let text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .unwrap_or_default();
                if text.trim().is_empty() {
                    self.error(Key::EmptyClipboard, None);
                } else if text.len() > 1024 * 1024 {
                    self.error(Key::TooLarge, None);
                } else {
                    self.clear();
                    self.prepared = None;
                    self.retry = false;
                    self.payload = Payload {
                        paths: vec![],
                        text: Some(text),
                    };
                    self.discover();
                }
            }
            Action::Rescan => {
                self.clear();
                self.discover();
            }
            Action::Qr => self.show_qr = !self.show_qr,
            Action::Peer(peer) => {
                if !self.has_payload() || self.sending() || self.packing.is_some() {
                    return;
                }
                let Some(name) = self.peers.get(&peer).cloned() else {
                    return;
                };
                let paths = self
                    .prepared
                    .as_ref()
                    .map(|p| p.paths.clone())
                    .unwrap_or_default();
                if paths.is_empty() && self.payload.text.is_none() {
                    return;
                }
                self.clear();
                self.retry = false;
                self.serial += 1;
                let id = format!("out-{}", self.serial);
                self.transfers.insert(
                    id.clone(),
                    Transfer {
                        name,
                        done: 0,
                        total: self.prepared.as_ref().map_or(0, |p| p.bytes),
                        outgoing: true,
                        pin: None,
                    },
                );
                self.request(Request::Send {
                    id,
                    peer,
                    paths,
                    text: self.payload.text.clone(),
                });
            }
            Action::StopPack => {
                if let Some(s) = &self.packing {
                    s.store(true, Ordering::Relaxed)
                }
            }
            Action::Answer(accept) => {
                if let Some(o) = self.offers.pop_front() {
                    if accept {
                        self.destinations.insert(o.id.clone(), o.folder);
                        self.transfers.insert(
                            o.id.clone(),
                            Transfer {
                                name: o.name.unwrap_or_default(),
                                done: 0,
                                total: o.total,
                                outgoing: false,
                                pin: None,
                            },
                        );
                    }
                    self.request(Request::Answer { id: o.id, accept });
                }
            }
            Action::Cancel(id) => self.request(Request::Cancel { id }),
            Action::Retry => {
                if !self.payload.paths.is_empty() {
                    self.select(self.payload.paths.clone())
                } else {
                    self.clear();
                    self.retry = false;
                    self.discover()
                }
            }
            Action::Copy => {
                if let Some(text) = &self.received {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                }
            }
            Action::Open(path) => native::open(path),
        }
        self.resize(w, cx);
        cx.notify()
    }

    pub fn event(&mut self, m: Msg, w: &mut Window, cx: &mut Context<Self>) {
        match m {
            Msg::Look(next) => {
                let change_material = self.look.as_ref().is_none_or(|old| {
                    old.dark() != next.dark() || old.material != next.material || old.glass != next.glass
                });
                self.language = Language::from_tag(&next.language);
                if change_material && !self.hidden {
                    self.glass.apply(w, &self.style, &self.theme, Some(&next));
                }
                self.look = Some(next);
            }
            Msg::Launch(l) => {
                self.anchor = l.anchor;
                self.style = l.style;
                if self.look.is_none() {
                    self.language = Language::resolve(l.lang.as_deref());
                }
                if let Some(theme) = l.theme {
                    self.theme = theme;
                }
                self.settings = l.settings;
                if !l.paths.is_empty() {
                    self.select(l.paths);
                } else if l.open_home && !self.sending() {
                    // A global shortcut from another app never resumes a stale file selection.
                    self.discard_draft();
                    if self.offers.is_empty() && self.transfers.is_empty() {
                        self.clear();
                    }
                }
                self.show(w, cx)
            }
            Msg::Hide => self.hide(w, cx),
            Msg::Tick => {
                if self.hidden && !self.busy() {
                    cx.quit();
                    return;
                }
                if self.hidden || self.remaining_secs().is_none() {
                    return;
                }
            }
            Msg::SavedMode(result) => {
                self.switching = false;
                if let Err(e) = result {
                    self.error(Key::ModeNotSaved, Some(e.to_string()));
                }
            }
            Msg::Selected(Pick::Destination, paths) => {
                self.picking = false;
                self.show(w, cx);
                if let Some(paths) = paths.filter(|p| !p.is_empty()) {
                    self.folder = paths[0].clone();
                    let dir = self.home.clone();
                    let folder = self.folder.clone();
                    thread::spawn(move || {
                        let _ = std::fs::write(
                            dir.join("destination"),
                            folder.to_string_lossy().as_bytes(),
                        );
                    });
                }
            }
            Msg::Packing(s, n) if self.serial == s => self.packed = n,
            Msg::Packed(s, r) if self.serial == s => {
                let cancelled = self
                    .packing
                    .take()
                    .is_some_and(|s| s.load(Ordering::Relaxed));
                if cancelled {
                    self.act(Action::Back, w, cx);
                } else {
                    match r {
                        Ok(p) => self.prepared = Some(p),
                        Err(e) => {
                            self.retry = true;
                            self.error(Key::PrepareFailed, Some(e));
                            self.end_search();
                        }
                    }
                }
            }
            Msg::Start(g, r) if g == self.generation => {
                self.starting = false;
                match r {
                    Ok(mut c) => {
                        for request in self.pending.drain(..) {
                            let _ = c.enqueue(request);
                        }
                        self.client = Some(c);
                    }
                    Err(e) => {
                        self.stop();
                        self.error(Key::HelperUnavailable, Some(e));
                        self.retry = self.has_payload();
                    }
                }
            }
            Msg::Remote(g, event) if g == self.generation => self.remote(event, w, cx),
            _ => return,
        }
        self.resize(w, cx);
        cx.notify();
    }

    fn remote(&mut self, event: Event, w: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Ready { version } if version == VERSION => {
                if let Some(c) = self.client.as_mut() {
                    for cmd in c.pending.take().unwrap_or_default() {
                        if let Err(e) = c.enqueue(cmd) {
                            self.error(Key::HelperUnavailable, Some(e.to_string()));
                            break;
                        }
                    }
                }
            }
            Event::Ready { .. } | Event::Lost(_) => {
                let reason = match event {
                    Event::Lost(e) => NoticeDetail::Diagnostic(e),
                    _ => NoticeDetail::Localized(Key::ProtocolVersion),
                };
                self.stop();
                self.retry = self.has_payload();
                self.message = Some((Key::HelperUnavailable, Some(reason)));
                self.failed = true;
                if self.hidden {
                    self.show(w, cx);
                }
            }
            Event::Peer {
                id,
                name,
                present,
                scanned,
            } => {
                if present && self.searching {
                    if scanned {
                        self.show_qr = false;
                    }
                    self.peers
                        .insert(id, name.unwrap_or_else(|| "Android".into()));
                } else {
                    self.peers.remove(&id);
                }
            }
            Event::Qr { rows } => self.qr = rows,
            Event::Receive {
                folder,
                always,
                expired,
            } => {
                // Expiry can race a mode change. Only a command response completes the switch.
                if !expired {
                    self.switching = false;
                }
                self.receiving = folder.map(|_| receive::Active::start(always, Instant::now()));
                if self.receiving.is_none() {
                    self.offers.clear();
                } else if self.always != always {
                    self.save_mode(always);
                }
            }
            Event::Offer(o) => {
                native::notify(w, self.t(Key::Incoming).into());
                self.offers.push_back(o);
                self.show(w, cx);
            }
            Event::Staging { id, token } => {
                if token.len() == 32
                    && token.bytes().all(|c| c.is_ascii_hexdigit())
                    && let Some(dir) = self.destinations.get(&id)
                {
                    self.staging
                        .insert(id, dir.join(format!(".quick-share-{token}.partial")));
                }
            }
            Event::Progress {
                id,
                done,
                total,
                pin,
            } => {
                if let Some(t) = self.transfers.get_mut(&id) {
                    if t.outgoing && pin.is_some() {
                        t.pin = pin;
                    }
                    t.done = done;
                    t.total = total;
                }
            }
            Event::End {
                id,
                outcome,
                paths,
                text,
                error,
            } => {
                self.staging.remove(&id);
                self.destinations.remove(&id);
                self.offers.retain(|o| o.id != id);
                let Some(t) = self.transfers.remove(&id) else {
                    return;
                };
                let success = matches!(outcome, Outcome::Ok);
                if t.outgoing {
                    self.prepared = None;
                    self.end_search();
                    self.retry = !success;
                    if success {
                        self.payload = Payload::default();
                    }
                } else if success {
                    self.arrived = paths.first().and_then(|p| p.parent().map(PathBuf::from));
                    self.received = text;
                }
                self.failed = !success;
                let status = match outcome {
                    Outcome::Ok => Key::Complete,
                    Outcome::Rejected => Key::Declined,
                    Outcome::Cancelled => Key::Cancelled,
                    Outcome::Failed => Key::Failed,
                };
                self.message = Some((status, error.map(NoticeDetail::Diagnostic)));
                native::notify(w, self.t(status).into());
                if self.hidden && (!success || self.received.is_some()) {
                    self.show(w, cx);
                }
            }
            Event::Error { error, receiving } => {
                if receiving {
                    self.switching = false;
                }
                self.error(Key::Failed, Some(error));
            }
        }
    }
}

/// Check the app's viewport against the native client during the PIN step.
/// No discovery, user settings or real transfer is needed.
#[::core::prelude::v1::test]
#[ignore = "requires an interactive Windows desktop"]
fn outgoing_pin_stays_compact_and_tracks_client_size() {
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetClientRect};
    let home = tempfile::tempdir().unwrap();
    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)), size(px(native::WIDTH), px(native::COMPACT)),
            ))),
            show: false,
            focus: false,
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let (tx, _rx) = futures::channel::mpsc::unbounded();
        let win = cx.open_window_sync(options, |w, cx| {
            cx.new(|cx| Panel::new(home.path().to_owned(), false, tx, w, cx))
        }).unwrap();
        cx.spawn(async move |cx| {
            win.update(cx, |p, w, c| {
                p.hidden = false;
                // Apply the same initial client bounds as show(), without taking focus.
                native::position(w, c, p.anchor, p.style.placement, p.height, false);
                p.payload.paths = vec!["a.txt".into(), "b.txt".into()];
                p.prepared = Some(pack::Prepared {
                    paths: p.payload.paths.clone(), bytes: 52, _staging: None,
                });
                p.transfers.insert("out".into(), Transfer {
                    name: "Phone".into(), outgoing: true, done: 0, total: 52, pin: None,
                });
                p.event(Msg::Remote(p.generation, Event::Progress {
                    id: "out".into(), done: 0, total: 52, pin: Some("1234".into()),
                }), w, c);
            }).unwrap();
            for (step, expected) in [native::COMPACT, native::EXPANDED, native::COMPACT].into_iter().enumerate() {
                if step != 0 {
                    win.update(cx, |p, w, c| p.act(Action::Settings, w, c)).unwrap();
                }
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                win.update(cx, |p, w, _| {
                    let mut r = RECT::default();
                    unsafe { GetClientRect(native::hwnd(w), &mut r).unwrap() };
                    let viewport = w.viewport_size();
                    let scale = w.scale_factor();
                    println!("step {step}: client {}x{}, viewport {viewport:?}, scale {scale}", r.right, r.bottom);
                    assert_eq!(p.height, expected);
                    assert_eq!(r.bottom, (expected * scale).round() as i32);
                    assert_eq!(r.bottom, (f32::from(viewport.height) * scale).round() as i32);
                    assert_eq!(r.right, (f32::from(viewport.width) * scale).round() as i32);
                }).unwrap();
            }
            drop(home);
            cx.update(|cx| cx.quit());
        }).detach();
    });
}

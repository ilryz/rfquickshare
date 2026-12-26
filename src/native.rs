use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
pub fn hwnd(window: &Window) -> HWND {
    let RawWindowHandle::Win32(w) = HasWindowHandle::window_handle(window).unwrap().as_raw() else {
        unreachable!()
    };
    HWND(w.hwnd.get() as _)
}

/// DWM must tint Mica and Acrylic according to the host even if Windows uses another theme.
pub fn material_tone(window: &Window, dark: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let value = i32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd(window),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const _ as _,
            std::mem::size_of_val(&value) as u32,
        );
    }
}

// The application owns the two icon sizes for the lifetime of the process.
// The panel and temporary notification icons borrow these handles.
fn app_icon(small: bool) -> HICON {
    use std::sync::OnceLock;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::core::PCWSTR;
    static SMALL: OnceLock<usize> = OnceLock::new();
    static LARGE: OnceLock<usize> = OnceLock::new();
    let cache = if small { &SMALL } else { &LARGE };
    let ptr = cache.get_or_init(|| unsafe {
        let size = GetSystemMetrics(if small { SM_CXSMICON } else { SM_CXICON });
        GetModuleHandleW(None)
            .and_then(|module| {
                LoadImageW(
                    Some(HINSTANCE(module.0)),
                    PCWSTR(101 as *const u16),
                    IMAGE_ICON,
                    size,
                    size,
                    LR_DEFAULTCOLOR,
                )
            })
            .map_or(0, |icon| icon.0 as usize)
    });
    HICON(*ptr as _)
}

pub fn set_icons(window: &Window) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    for kind in [ICON_SMALL, ICON_BIG] {
        let icon = app_icon(kind == ICON_SMALL);
        if !icon.0.is_null() {
            unsafe {
                SendMessageW(
                    hwnd(window),
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}

pub fn ui_language() -> String {
    let mut name = [0u16; 85];
    let len = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut name), 0) };
    String::from_utf16_lossy(&name[..len.max(1) as usize - 1])
}

pub const WIDTH: f32 = 360.;
pub const COMPACT: f32 = 300.;
pub const EXPANDED: f32 = 410.;

// Mirror rf_win::dock::panel::place_on_edge. The live centre hands us its client
// rectangle, not its outer frame. A taller page grows up from the very same corner.
fn rect(work: RECT, anchor: Option<[i32; 4]>, scale: f32, height: f32) -> [i32; 4] {
    let (r, b) = match anchor {
        Some([_, _, r, b]) => (r, b),
        None => (
            work.right - (12. * scale).round() as i32,
            work.bottom - (8. * scale).round() as i32,
        ),
    };
    let w = ((WIDTH * scale).round() as i32).clamp(1, (work.right - work.left).max(1));
    let h = ((height * scale).round() as i32).clamp(1, (work.bottom - work.top).max(1));
    [
        r.saturating_sub(w).clamp(work.left, work.right - w),
        b.saturating_sub(h).clamp(work.top, work.bottom - h),
        w,
        h,
    ]
}

fn unanchored(
    work: RECT,
    screen: RECT,
    dock: crate::dock::Placement,
    scale: f32,
) -> Option<[i32; 4]> {
    if !dock.enabled {
        return None;
    }
    let edge = (dock.edge_gap * scale * dock.size).round() as i32;
    let side = (12. * scale * dock.size).round() as i32;
    let normal = 48. * dock.side;
    let thickness = ((if dock.tall { normal.max(72. * dock.size) } else { normal }) * scale).round() as i32;
    let gap = (8. * scale).round() as i32;
    // rcWork already excludes a reserved Dock. Count that band only once.
    // Allow two device pixels for independent rounding of the margins.
    let band = ((72. + 2. * dock.edge_gap) * scale * dock.size).round() as i32;
    let origin = |work: i32, screen: i32| {
        if dock.reserve && screen - work <= band + 2 {
            screen
        } else {
            work
        }
    };
    let (r, b) = if dock.right {
        (
            origin(work.right, screen.right) - edge - thickness - gap,
            work.bottom - side,
        )
    } else {
        (
            work.right - side,
            origin(work.bottom, screen.bottom) - edge - thickness - gap,
        )
    };
    Some([r, b, r, b])
}

fn insets(h: HWND) -> [i32; 4] {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    let (mut window, mut client, mut pt) = (RECT::default(), RECT::default(), POINT::default());
    unsafe {
        if GetWindowRect(h, &mut window).is_err()
            || GetClientRect(h, &mut client).is_err()
            || !ClientToScreen(h, &mut pt).as_bool()
            || client.right <= 0
            || client.bottom <= 0
        {
            return [0; 4];
        }
    }
    [
        (pt.x - window.left).max(0),
        (pt.y - window.top).max(0),
        (window.right - pt.x - client.right).max(0),
        (window.bottom - pt.y - client.bottom).max(0),
    ]
}

pub fn position(
    window: &mut Window,
    cx: &mut gpui_kit::App,
    anchor: Option<[i32; 4]>,
    dock: crate::dock::Placement,
    height: f32,
    activate: bool,
) {
    use windows::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    let h = hwnd(window);
    unsafe {
        let mut pt = POINT::default();
        if let Some([l, t, r, b]) = anchor {
            pt.x = l.midpoint(r);
            pt.y = t.midpoint(b);
        } else if !activate {
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r).is_err() {
                return;
            }
            pt.x = r.left.midpoint(r.right);
            pt.y = r.top.midpoint(r.bottom);
        } else if let Some([x, y]) = dock.source {
            pt = POINT { x, y };
        } else {
            let _ = GetCursorPos(&mut pt);
        }
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut info).as_bool() {
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let scale = dx as f32 / 96.;
            let primary = info.dwFlags & MONITORINFOF_PRIMARY != 0;
            let corner = anchor.or_else(|| {
                if dock.primary_only && !primary {
                    None
                } else {
                    unanchored(info.rcWork, info.rcMonitor, dock, scale)
                }
            });
            let mut usable = info.rcWork;
            if let Some([_, _, r, b]) = corner {
                usable.right = usable.right.max(r.min(info.rcMonitor.right));
                usable.bottom = usable.bottom.max(b.min(info.rcMonitor.bottom));
            }
            let [x, y, width, height] = rect(usable, corner, scale, height);
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &DWMWCP_ROUND as *const _ as _,
                std::mem::size_of_val(&DWMWCP_ROUND) as u32,
            );
            // The Windows frame changes with DPI. Measure again after switching monitors.
            for _ in 0..2 {
                let [l, t, r, b] = insets(h);
                let top = if anchor.is_some() || dock.source.is_some() {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                };
                let flags = if activate {
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                } else {
                    SWP_NOACTIVATE | SWP_NOZORDER
                };
                let _ = SetWindowPos(
                    h,
                    Some(top),
                    x - l,
                    y - t,
                    width + l + r,
                    height + t + b,
                    flags,
                );
            }
            // SetWindowPos can defer GPUI's resize callback. Use the actual
            // client size for this frame instead of a private GPUI message ID.
            window.bounds_changed(cx);
        }
        if !activate {
            return;
        }
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
    window.activate_window()
}

#[test]
fn no_anchor_selects_lower_right_for_all_pages() {
    let area = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    assert_eq!(rect(area, None, 1., COMPACT), [1548, 732, 360, 300]);
    assert_eq!(rect(area, None, 1., EXPANDED), [1548, 622, 360, 410]);
    let small = RECT {
        left: -300,
        top: 100,
        right: 0,
        bottom: 440,
    };
    assert_eq!(rect(small, None, 1.5, EXPANDED), [-300, 100, 300, 340]);
}

#[test]
fn reserved_space_is_counted_once() {
    let screen = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let work = RECT {
        bottom: 1000,
        ..screen
    };
    let dock = crate::dock::Placement {
        enabled: true,
        reserve: true,
        edge_gap: 4.,
        size: 1.,
        side: 1.,
        ..Default::default()
    };
    assert_eq!(
        unanchored(work, screen, dock, 1.),
        Some([1908, 1020, 1908, 1020])
    );
    assert_eq!(
        unanchored(
            screen,
            screen,
            crate::dock::Placement {
                right: true,
                ..dock
            },
            1.
        ),
        Some([1860, 1068, 1860, 1068])
    );
}
#[test]
fn files_and_control_centre_align_at_150_percent_with_reserved_dock() {
    let screen = RECT { left: 0, top: 0, right: 3840, bottom: 2160 };
    let work = RECT { bottom: 2052, ..screen };
    let dock = crate::dock::Placement {
        enabled: true, reserve: true, edge_gap: 4., size: 0.9, side: 0.9, ..Default::default()
    };
    let corner = unanchored(work, screen, dock, 1.5);
    // Right island 16 px from the side, 5 px from the bottom, 65 px tall.
    let live = Some([3284, 1500, 3824, 2078]);
    assert_eq!(rect(screen, corner, 1.5, COMPACT), rect(screen, live, 1.5, COMPACT));
    assert_eq!(rect(screen, corner, 1.5, COMPACT), [3284, 1628, 540, 450]);
    assert_eq!(unanchored(work, screen, crate::dock::Placement { enabled: false, ..dock }, 1.5), None);
}

#[test]
fn tall_side_uses_the_larger_island_and_honours_the_edge_gap() {
    let screen = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
    let dock = crate::dock::Placement {
        enabled: true, tall: true, right: true, size: 1., side: 0.75, edge_gap: 10., ..Default::default()
    };
    assert_eq!(unanchored(screen, screen, dock, 1.), Some([-90, 1068, -90, 1068]));
}

pub fn hide(window: &Window) {
    unsafe {
        let _ = ShowWindow(hwnd(window), SW_HIDE);
    }
}
pub fn error(text: &str) {
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from("Quick Share"),
            MB_OK | MB_ICONERROR,
        );
    }
}
// Only offer Open for one complete web URL. Use the serialized URL when the
// user clicks the button. Any other received text can still be copied.
pub fn received_url(text: &str) -> Option<String> {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"))?;
    if text.len() > 2048 || rest.starts_with('/')
        || text.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"'))
    {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    (url.host().is_some() && url.username().is_empty() && url.password().is_none())
        .then(|| url.to_string())
}

#[test]
fn only_single_web_urls_can_be_opened() {
    for bad in ["file:///C:/test", "http://", "https:///example.org", "https://a\nb",
                "https://a b", "https://a\0b", "https://a@example.org", "https://a\\b"] {
        assert_eq!(received_url(bad), None);
    }
    assert_eq!(received_url("https://example.org/a?q=1").as_deref(), Some("https://example.org/a?q=1"));
    assert_eq!(received_url("http://example.org/ё").as_deref(), Some("http://example.org/%D1%91"));
}

pub fn open(s: String) {
    std::thread::spawn(move || unsafe {
        let _ = ShellExecuteW(
            None,
            windows::core::w!("open"),
            &HSTRING::from(s),
            None,
            None,
            SW_SHOWNORMAL,
        );
    });
}

// A transient shell notification works without a registered Start menu shortcut.
pub fn notify(window: &Window, text: String) {
    use std::sync::atomic::{AtomicU32, Ordering};
    // An offer and its outcome can arrive before the first icon expires.
    static NEXT_ID: AtomicU32 = AtomicU32::new(1);
    let icon_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let id = hwnd(window).0 as usize;
    std::thread::spawn(move || unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(id as _),
            uID: icon_id,
            uFlags: NIF_ICON | NIF_TIP,
            ..Default::default()
        };
        n.hIcon = app_icon(true);
        for (c, v) in n.szTip.iter_mut().zip("Quick Share".encode_utf16()) {
            *c = v;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &n);
        n.uFlags = NIF_INFO;
        n.hBalloonIcon = app_icon(false);
        n.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        for (c, v) in n.szInfoTitle.iter_mut().zip("Quick Share".encode_utf16()) {
            *c = v;
        }
        for (c, v) in n.szInfo.iter_mut().take(255).zip(text.encode_utf16()) {
            *c = v;
        }
        let _ = Shell_NotifyIconW(NIM_MODIFY, &n);
        std::thread::sleep(std::time::Duration::from_secs(8));
        let _ = Shell_NotifyIconW(NIM_DELETE, &n);
    });
}

#[test]
fn fits_negative_monitor() {
    let area = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1000,
    };
    assert_eq!(
        rect(area, Some([-560, 200, -20, 990]), 1.5, COMPACT),
        [-560, 540, 540, 450]
    );
    assert_eq!(
        rect(area, Some([-560, 200, -20, 990]), 1.5, EXPANDED),
        [-560, 375, 540, 615]
    );
}

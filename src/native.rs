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

// The application owns the two icon sizes for the lifetime of the process.
// Both the panel and the temporary notification icon borrow these handles.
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
    let edge = (4. * scale * dock.size).round() as i32;
    let side = (12. * scale * dock.size).round() as i32;
    let thickness = ((if dock.tall { 72. } else { 48. }) * scale * dock.side).round() as i32;
    let gap = (8. * scale).round() as i32;
    // rcWork already excludes a reserved Dock. Count that band only once.
    let origin = |work: i32, screen: i32| {
        if dock.reserve && screen - work <= (100. * scale * dock.size).round() as i32 {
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
    window: &Window,
    anchor: Option<[i32; 4]>,
    dock: crate::dock::Placement,
    height: f32,
    activate: bool,
) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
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
            let corner = anchor.or_else(|| unanchored(info.rcWork, info.rcMonitor, dock, scale));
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
                let top = if anchor.is_some() {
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
            let _ = PostMessageW(Some(h), WM_USER + 11, WPARAM(0), LPARAM(0));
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
    let id = hwnd(window).0 as usize;
    std::thread::spawn(move || unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(id as _),
            uID: 1,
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

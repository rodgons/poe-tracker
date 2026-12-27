// The in-game panels' window glue GPUI doesn't have: move a window, show it without taking focus,
// hide it, keep it above a full-screen game and out of the way of clicks meant for focus. Raw
// calls on the window's native handle, per OS. Positions are logical pixels, global.
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

fn raw(window: &Window) -> Option<RawWindowHandle> {
    HasWindowHandle::window_handle(window).ok().map(|h| h.as_raw())
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::{msg_send, runtime::AnyObject};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSSize {
        w: f64,
        h: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSRect {
        origin: NSPoint,
        size: NSSize,
    }
    unsafe impl objc2::Encode for NSPoint {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl objc2::Encode for NSSize {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl objc2::Encode for NSRect {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGRect", &[NSPoint::ENCODING, NSSize::ENCODING]);
    }

    fn ns_window(window: &Window) -> Option<*mut AnyObject> {
        let RawWindowHandle::AppKit(h) = raw(window)? else { return None };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        let w: *mut AnyObject = unsafe { msg_send![view, window] };
        (!w.is_null()).then_some(w)
    }

    // NSWindowCollectionBehavior bits
    const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
    const STATIONARY: usize = 1 << 4;
    const FULL_SCREEN_AUXILIARY: usize = 1 << 8;
    // NSScreenSaverWindowLevel
    const SCREEN_SAVER_LEVEL: isize = 1000;

    /// Lets the panel appear over a game in its own full-screen Space. (GPUI makes a pop-up a
    /// non-activating NSPanel already, so clicks never take focus from the game.)
    pub fn panel(window: &Window) {
        let Some(w) = ns_window(window) else { return };
        unsafe {
            let _: () = msg_send![w, setLevel: SCREEN_SAVER_LEVEL];
            let _: () = msg_send![w, setCollectionBehavior: CAN_JOIN_ALL_SPACES | STATIONARY | FULL_SCREEN_AUXILIARY];
            let _: () = msg_send![w, setHidesOnDeactivate: false];
            let _: () = msg_send![w, setBecomesKeyOnlyIfNeeded: true];
        }
    }

    fn primary_height() -> f64 {
        unsafe {
            let screens: *mut AnyObject = msg_send![objc2::class!(NSScreen), screens];
            let count: usize = msg_send![screens, count];
            if count == 0 {
                return 0.;
            }
            let first: *mut AnyObject = msg_send![screens, objectAtIndex: 0usize];
            let frame: NSRect = msg_send![first, frame];
            frame.size.h
        }
    }

    pub fn move_to(window: &Window, x: f64, y: f64) {
        let Some(w) = ns_window(window) else { return };
        // Cocoa counts from the primary screen's bottom-left
        let p = NSPoint { x, y: primary_height() - y };
        // AppKit tells GPUI about a move while the move happens, and GPUI can't take that while
        // it's in the middle of the update that asked for the move: its window bounds, pointer
        // position and screen would go stale. So the move waits for the update to end.
        struct Win(*mut AnyObject);
        // the main queue runs it on the main thread, where the window belongs
        unsafe impl Send for Win {}
        let w = Win(unsafe { msg_send![w, retain] });
        dispatch2::DispatchQueue::main().exec_async(move || {
            let w = w;
            unsafe {
                let _: () = msg_send![w.0, setFrameTopLeftPoint: p];
                let _: () = msg_send![w.0, release];
            }
        });
    }

    pub fn show(window: &Window) {
        let Some(w) = ns_window(window) else { return };
        unsafe {
            let _: () = msg_send![w, orderFrontRegardless];
        }
    }

    pub fn hide(window: &Window) {
        let Some(w) = ns_window(window) else { return };
        unsafe {
            let nil: *mut AnyObject = std::ptr::null_mut();
            let _: () = msg_send![w, orderOut: nil];
        }
    }

    pub fn scale(_: &Window) -> f64 {
        1.
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    fn hwnd(window: &Window) -> Option<HWND> {
        let RawWindowHandle::Win32(h) = raw(window)? else { return None };
        Some(h.hwnd.get() as HWND)
    }

    /// Clicking the panel mustn't take focus from the game.
    pub fn panel(window: &Window) {
        let Some(h) = hwnd(window) else { return };
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize);
        }
    }

    pub fn scale(window: &Window) -> f64 {
        window.scale_factor() as f64
    }

    pub fn move_to(window: &Window, x: f64, y: f64) {
        let Some(h) = hwnd(window) else { return };
        let s = scale(window);
        unsafe {
            SetWindowPos(h, HWND_TOPMOST, (x * s).round() as i32, (y * s).round() as i32, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn show(window: &Window) {
        let Some(h) = hwnd(window) else { return };
        unsafe {
            ShowWindow(h, SW_SHOWNOACTIVATE);
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE);
        }
    }

    pub fn hide(window: &Window) {
        let Some(h) = hwnd(window) else { return };
        unsafe {
            ShowWindow(h, SW_HIDE);
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::sync::OnceLock;
    use x11::xlib;

    /// An Xlib connection of our own: windows are the X server's, so any client may move them.
    fn display() -> Option<*mut xlib::Display> {
        struct D(*mut xlib::Display);
        unsafe impl Send for D {}
        unsafe impl Sync for D {}
        static DISPLAY: OnceLock<D> = OnceLock::new();
        let d = DISPLAY.get_or_init(|| D(unsafe { xlib::XOpenDisplay(std::ptr::null()) })).0;
        (!d.is_null()).then_some(d)
    }

    fn xid(window: &Window) -> Option<u64> {
        match raw(window)? {
            RawWindowHandle::Xcb(h) => Some(h.window.get() as u64),
            RawWindowHandle::Xlib(h) => Some(h.window),
            _ => None,
        }
    }

    pub fn panel(_: &Window) {
        // a GPUI pop-up on X11 is override-redirect: above other windows and never focused
    }

    pub fn scale(window: &Window) -> f64 {
        window.scale_factor() as f64
    }

    pub fn move_to(window: &Window, x: f64, y: f64) {
        let (Some(d), Some(w)) = (display(), xid(window)) else { return };
        let s = scale(window);
        unsafe {
            xlib::XMoveWindow(d, w, (x * s).round() as i32, (y * s).round() as i32);
            xlib::XFlush(d);
        }
    }

    pub fn show(window: &Window) {
        let (Some(d), Some(w)) = (display(), xid(window)) else { return };
        unsafe {
            xlib::XMapRaised(d, w);
            xlib::XFlush(d);
        }
    }

    pub fn hide(window: &Window) {
        let (Some(d), Some(w)) = (display(), xid(window)) else { return };
        unsafe {
            xlib::XUnmapWindow(d, w);
            xlib::XFlush(d);
        }
    }
}

pub use imp::{hide, move_to, panel, scale, show};

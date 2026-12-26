// macOS app and permission glue, done with raw AppKit messages.
use objc2::{msg_send, runtime::AnyObject};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

pub fn request_listen_permission() {
    // Shows the Input Monitoring prompt the first time; harmless afterwards.
    unsafe {
        if !CGPreflightListenEventAccess() {
            CGRequestListenEventAccess();
        }
    }
}

pub fn listen_permission() -> &'static str {
    if unsafe { CGPreflightListenEventAccess() } {
        "Input Monitoring granted"
    } else {
        "Input Monitoring NOT granted"
    }
}

/// Brings the app forward so the Main window takes keyboard focus. The app runs as an
/// accessory (no Dock icon), which otherwise never becomes active.
pub fn activate() {
    unsafe {
        let app: *mut AnyObject = msg_send![objc2::class!(NSApplication), sharedApplication];
        // activateIgnoringOtherApps: is deprecated from macOS 14, which has `activate`
        let modern: bool = msg_send![app, respondsToSelector: objc2::sel!(activate)];
        if modern {
            let _: () = msg_send![app, activate];
        } else {
            let _: () = msg_send![app, activateIgnoringOtherApps: true];
        }
    }
}

/// Shows the Dock icon while the Main window is open (a regular app), and hides it again after
/// (an accessory app).
pub fn set_dock_icon(shown: bool) {
    unsafe {
        let app: *mut AnyObject = msg_send![objc2::class!(NSApplication), sharedApplication];
        // NSApplicationActivationPolicyRegular = 0, Accessory = 1
        let policy: isize = if shown { 0 } else { 1 };
        let _: bool = msg_send![app, setActivationPolicy: policy];
    }
}

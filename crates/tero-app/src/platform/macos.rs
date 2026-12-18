//! AppKit: a title bar as tall as the chrome band, dragged only where the
//! app says.
//!
//! An empty unified toolbar makes AppKit's title bar 52 pt tall and centre
//! the traffic lights in it, the system's own layout for
//! full-height-chrome apps. AppKit keeps them there through resizes,
//! full screen and focus changes, so this runs once per window.
//!
//! That toolbar would make the whole band a native drag region: AppKit
//! moves the window on any press-and-drag there, before the app sees it,
//! so a tab could never be picked up. The window is therefore not movable
//! by AppKit; the app moves it from the band's empty space only
//! (`window::drag`, AppKit's `performWindowDragWithEvent`).
use super::DoubleClick;
use iced::window::{self, raw_window_handle::RawWindowHandle};
use objc2_app_kit::{NSToolbar, NSView, NSWindowToolbarStyle, NSWorkspace};
use objc2_foundation::{MainThreadMarker, NSString, NSUserDefaults};

pub fn prepare(handle: &dyn window::Window) {
    let Ok(h) = handle.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = h.as_raw() else {
        return;
    };
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: the handle is the live NSView of this window, and we are on
    // the main thread (checked above).
    let view: &NSView = unsafe { appkit.ns_view.cast().as_ref() };
    let Some(ns_window) = view.window() else {
        return;
    };
    // SAFETY: plain AppKit calls on this window, on the main thread.
    unsafe {
        ns_window.setMovable(false);
        if ns_window.toolbar().is_some() {
            return;
        }
        let toolbar = NSToolbar::new(mtm);
        toolbar.setShowsBaselineSeparator(false);
        ns_window.setToolbar(Some(&toolbar));
        ns_window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    }
}

/// The system's "Reduce motion" accessibility setting.
pub fn reduce_motion() -> bool {
    // SAFETY: a read of a workspace property; NSWorkspace's shared
    // instance may be used from any thread.
    unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
}

/// System Settings › Desktop & Dock › "Double-click a window's title bar
/// to": `AppleActionOnDoubleClick`, or the older
/// `AppleMiniaturizeOnDoubleClick`.
pub fn double_click() -> DoubleClick {
    // SAFETY: reading the user's defaults; NSUserDefaults is thread-safe.
    unsafe {
        let defaults = NSUserDefaults::standardUserDefaults();
        let action = defaults.stringForKey(&NSString::from_str("AppleActionOnDoubleClick"));
        let minimize = defaults.boolForKey(&NSString::from_str("AppleMiniaturizeOnDoubleClick"));
        from_setting(action.map(|s| s.to_string()).as_deref(), minimize)
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// The modifier flags the system holds for a source state.
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

/// `kCGEventSourceStateCombinedSessionState`.
const COMBINED_SESSION_STATE: i32 = 0;
/// `kCGEventFlagMaskAlphaShift`: Caps Lock.
const ALPHA_SHIFT: u64 = 0x0001_0000;

pub fn caps_lock() -> bool {
    // SAFETY: a pure query of the session's key state; no pointers.
    unsafe { CGEventSourceFlagsState(COMBINED_SESSION_STATE) & ALPHA_SHIFT != 0 }
}

/// "Minimize", "None", or anything else ("Maximize", "Fill", unset)
/// zooms, unless the older minimize switch is on and the newer setting is
/// unset.
fn from_setting(action: Option<&str>, older_minimize: bool) -> DoubleClick {
    match action {
        Some("Minimize") => DoubleClick::Minimize,
        Some("None") => DoubleClick::Nothing,
        Some(_) => DoubleClick::Zoom,
        None if older_minimize => DoubleClick::Minimize,
        None => DoubleClick::Zoom,
    }
}

#[cfg(test)]
mod tests {
    use super::{DoubleClick, from_setting};

    #[test]
    fn a_title_bar_double_click_does_what_the_system_setting_says() {
        assert_eq!(from_setting(Some("Maximize"), false), DoubleClick::Zoom);
        assert_eq!(from_setting(Some("Fill"), false), DoubleClick::Zoom);
        assert_eq!(from_setting(Some("Minimize"), false), DoubleClick::Minimize);
        assert_eq!(from_setting(Some("None"), true), DoubleClick::Nothing);
        assert_eq!(from_setting(None, true), DoubleClick::Minimize);
        assert_eq!(from_setting(None, false), DoubleClick::Zoom);
    }
}

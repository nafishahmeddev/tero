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

/// System Settings › Desktop & Dock › "Double-click a window's title bar
/// to": `AppleActionOnDoubleClick`, or the older
/// `AppleMiniaturizeOnDoubleClick`.
/// The system's "Reduce motion" accessibility setting.
pub fn reduce_motion() -> bool {
    // SAFETY: a read of a workspace property; NSWorkspace's shared
    // instance may be used from any thread.
    unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
}

pub fn double_click() -> DoubleClick {
    // SAFETY: reading the user's defaults; NSUserDefaults is thread-safe.
    unsafe {
        let defaults = NSUserDefaults::standardUserDefaults();
        let action = defaults.stringForKey(&NSString::from_str("AppleActionOnDoubleClick"));
        let minimize = defaults.boolForKey(&NSString::from_str("AppleMiniaturizeOnDoubleClick"));
        DoubleClick::from_setting(action.map(|s| s.to_string()).as_deref(), minimize)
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

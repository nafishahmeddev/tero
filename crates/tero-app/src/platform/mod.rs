//! What the window needs from the operating system beyond iced.
#[cfg(target_os = "macos")]
mod macos;

use iced::window;

/// Ready the window for the app's own title bar. On macOS: centre the
/// traffic lights in the chrome band (the system puts
/// them in a 28 pt title bar otherwise), and leave moving the window to
/// the app, so tabs can be dragged. Runs once the window exists. Nothing
/// to do elsewhere.
pub fn prepare_window(handle: &dyn window::Window) {
    #[cfg(target_os = "macos")]
    macos::prepare(handle);
    #[cfg(not(target_os = "macos"))]
    let _ = handle;
}

/// Whether the user asked the system for less motion.
pub fn reduce_motion() -> bool {
    #[cfg(target_os = "macos")]
    return macos::reduce_motion();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Whether Caps Lock is on now (a password field warns about it). iced
/// reports no Caps Lock state, so it is asked of the system; `false`
/// where it cannot be read.
pub fn caps_lock() -> bool {
    #[cfg(target_os = "macos")]
    return macos::caps_lock();
    #[cfg(not(target_os = "macos"))]
    false
}

/// What a double-click on the title bar's empty space does. Only macOS
/// has a setting that picks something other than zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "only macOS's setting picks Minimize or Nothing")
)]
pub enum DoubleClick {
    Zoom,
    Minimize,
    Nothing,
}

impl DoubleClick {
    /// The user's choice; zoom where the system has no such setting.
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        return macos::double_click();
        #[cfg(not(target_os = "macos"))]
        DoubleClick::Zoom
    }
}

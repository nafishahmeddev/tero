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

/// What a double-click on the title bar's empty space does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoubleClick {
    Zoom,
    Minimize,
    Nothing,
}

impl DoubleClick {
    /// From macOS's setting: "Minimize", "None", or anything else
    /// ("Maximize", "Fill", unset) zooms, unless the older minimize
    /// switch is on and the newer setting is unset.
    pub fn from_setting(action: Option<&str>, older_minimize: bool) -> Self {
        match action {
            Some("Minimize") => DoubleClick::Minimize,
            Some("None") => DoubleClick::Nothing,
            Some(_) => DoubleClick::Zoom,
            None if older_minimize => DoubleClick::Minimize,
            None => DoubleClick::Zoom,
        }
    }

    /// The user's choice; zoom where the system has no such setting.
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        return macos::double_click();
        #[cfg(not(target_os = "macos"))]
        DoubleClick::Zoom
    }
}

#[cfg(test)]
mod tests {
    use super::DoubleClick;

    #[test]
    fn a_title_bar_double_click_does_what_the_system_setting_says() {
        assert_eq!(
            DoubleClick::from_setting(Some("Maximize"), false),
            DoubleClick::Zoom
        );
        assert_eq!(
            DoubleClick::from_setting(Some("Fill"), false),
            DoubleClick::Zoom
        );
        assert_eq!(
            DoubleClick::from_setting(Some("Minimize"), false),
            DoubleClick::Minimize
        );
        assert_eq!(
            DoubleClick::from_setting(Some("None"), true),
            DoubleClick::Nothing
        );
        assert_eq!(DoubleClick::from_setting(None, true), DoubleClick::Minimize);
        assert_eq!(DoubleClick::from_setting(None, false), DoubleClick::Zoom);
    }
}

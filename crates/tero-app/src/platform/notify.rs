//! System notifications. On macOS through the user-notification
//! framework, in process, with a delegate that hears clicks. The system
//! raises them only for a bundled app, so `cargo run` goes without.
//! Elsewhere there are none yet.
use crate::session::SessionId;
use iced::futures::Stream;
use std::sync::{Mutex, OnceLock, PoisonError};
use tokio::sync::mpsc;

/// Whether notifications may be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "macos"),
    expect(
        dead_code,
        reason = "only macOS's notification centre answers these; elsewhere \
                  Tero has no notifications yet"
    )
)]
pub enum Permission {
    /// Asked the first time one is shown.
    NotAsked,
    Allowed,
    /// Turned off in the system's settings.
    Denied,
    /// This build or system has none.
    Unavailable,
}

/// Where clicks on notifications go: the session each was about.
fn clicked() -> &'static Mutex<Option<mpsc::UnboundedSender<SessionId>>> {
    static CLICKED: OnceLock<Mutex<Option<mpsc::UnboundedSender<SessionId>>>> = OnceLock::new();
    CLICKED.get_or_init(|| Mutex::new(None))
}

/// The sessions of notifications clicked from now on. One listener at a
/// time: a new one takes over.
pub fn clicks() -> impl Stream<Item = SessionId> {
    let (tx, rx) = mpsc::unbounded_channel();
    *clicked().lock().unwrap_or_else(PoisonError::into_inner) = Some(tx);
    crate::net::receiver_stream(rx)
}

/// What a session's notifications are called: one takes the place of the
/// one before it.
fn identifier(session: SessionId) -> String {
    format!("tero-session-{session}")
}

/// The session a notification's identifier names: read back when a
/// notification is clicked, which only macOS reports yet.
#[cfg(any(target_os = "macos", test))]
fn session_of(identifier: &str) -> Option<SessionId> {
    identifier.strip_prefix("tero-session-")?.parse().ok()
}

#[cfg(target_os = "macos")]
fn on_click(identifier: &str) {
    let Some(session) = session_of(identifier) else {
        return;
    };
    if let Some(tx) = clicked()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        let _ = tx.send(session);
    }
}

/// Raise a notification about `session`, asking for permission the first
/// time.
pub fn show(session: SessionId, title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    macos::show(&identifier(session), title, body);
    #[cfg(not(target_os = "macos"))]
    let _ = (identifier(session), title, body);
}

/// Whether notifications may be shown. Blocks briefly: call it off the
/// UI thread.
pub fn permission() -> Permission {
    #[cfg(target_os = "macos")]
    return macos::permission();
    #[cfg(not(target_os = "macos"))]
    Permission::Unavailable
}

/// Open the system's settings for notifications.
pub fn open_settings() {
    #[cfg(target_os = "macos")]
    macos::open_settings();
}

#[cfg(target_os = "macos")]
mod macos {
    use super::Permission;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability};
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotification, UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
        UNNotificationRequest, UNNotificationResponse, UNNotificationSettings, UNNotificationSound,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use std::ptr::NonNull;
    use std::sync::{OnceLock, mpsc};
    use std::time::Duration;

    /// How long a question to the system may take.
    const ASKING: Duration = Duration::from_secs(2);

    declare_class!(
        struct Delegate;

        // The system calls it on a queue of its own.
        unsafe impl ClassType for Delegate {
            type Super = NSObject;
            type Mutability = mutability::InteriorMutable;
            const NAME: &'static str = "TeroNotificationDelegate";
        }

        impl DeclaredClass for Delegate {}

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            #[method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:)]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &block2::Block<dyn Fn()>,
            ) {
                // SAFETY: reading the response the system handed over.
                unsafe {
                    if response
                        .actionIdentifier()
                        .isEqualToString(UNNotificationDefaultActionIdentifier)
                    {
                        let id = response.notification().request().identifier();
                        super::on_click(&id.to_string());
                    }
                }
                done.call(());
            }

            // Tero raises one only for what is out of sight, which can be
            // a tab behind while Tero is in front: show it then too.
            #[method(userNotificationCenter:willPresentNotification:withCompletionHandler:)]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                done: &block2::Block<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                done.call((UNNotificationPresentationOptions::UNNotificationPresentationOptionBanner
                    | UNNotificationPresentationOptions::UNNotificationPresentationOptionSound,));
            }
        }
    );

    // SAFETY: it holds nothing, and NSObject may be used from any thread.
    unsafe impl Send for Delegate {}
    // SAFETY: as above.
    unsafe impl Sync for Delegate {}

    impl Delegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            // SAFETY: NSObject's init, on a class with no ivars of its own.
            unsafe { msg_send_id![super(this), init] }
        }
    }

    /// The notification centre, with Tero's delegate set; `None` when Tero
    /// isn't a bundled app, where asking for it would fail.
    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        static DELEGATE: OnceLock<Option<Retained<Delegate>>> = OnceLock::new();
        // SAFETY: plain reads of the main bundle and the shared centre;
        // the delegate is kept for the life of the app, as the centre
        // holds it weakly.
        unsafe {
            DELEGATE
                .get_or_init(|| {
                    NSBundle::mainBundle().bundleIdentifier()?;
                    let delegate = Delegate::new();
                    let center = UNUserNotificationCenter::currentNotificationCenter();
                    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                    Some(delegate)
                })
                .as_ref()?;
            Some(UNUserNotificationCenter::currentNotificationCenter())
        }
    }

    pub fn show(id: &str, title: &str, body: &str) {
        let Some(center) = center() else { return };
        let (id, title, body) = (
            NSString::from_str(id),
            NSString::from_str(title),
            NSString::from_str(body),
        );
        let send = center.clone();
        let asked = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            if !granted.as_bool() {
                return;
            }
            // SAFETY: building and adding a request on the system's queue.
            unsafe {
                let content = UNMutableNotificationContent::new();
                content.setTitle(&title);
                content.setBody(&body);
                content.setSound(Some(&UNNotificationSound::defaultSound()));
                let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                    &id, &content, None,
                );
                send.addNotificationRequest_withCompletionHandler(&request, None);
            }
        });
        let options = UNAuthorizationOptions::UNAuthorizationOptionAlert
            | UNAuthorizationOptions::UNAuthorizationOptionSound;
        // SAFETY: the block lives as long as the system needs it (RcBlock).
        unsafe { center.requestAuthorizationWithOptions_completionHandler(options, &asked) };
    }

    pub fn permission() -> Permission {
        let Some(center) = center() else {
            return Permission::Unavailable;
        };
        let (tx, rx) = mpsc::channel();
        let told = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system hands over valid settings.
            let status = unsafe { settings.as_ref().authorizationStatus() };
            let _ = tx.send(status);
        });
        // SAFETY: the block lives as long as the system needs it.
        unsafe { center.getNotificationSettingsWithCompletionHandler(&told) };
        match rx.recv_timeout(ASKING) {
            Ok(UNAuthorizationStatus::NotDetermined) => Permission::NotAsked,
            Ok(UNAuthorizationStatus::Denied) => Permission::Denied,
            Ok(_) => Permission::Allowed,
            Err(_) => Permission::Unavailable,
        }
    }

    pub fn open_settings() {
        let url = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";
        let _ = std::process::Command::new("/usr/bin/open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_names_its_session() {
        assert_eq!(session_of(&identifier(42)), Some(42));
        assert_eq!(session_of("other-42"), None);
        assert_eq!(session_of("tero-session-x"), None);
    }
}

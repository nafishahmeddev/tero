//! The system's own model on this Mac, through the small library built
//! from `shim/OnDevice.swift`. The library is opened the first time the
//! provider is asked anything, so with AI off it is never loaded; where
//! it is missing or will not open (an older macOS, an Intel Mac) the
//! model is simply not supported.

use super::{Availability, Provider, ProviderKind, Unready};
use crate::AiError;
use crate::prompt::Prompt;
use futures::stream::{self, BoxStream};
use futures::{StreamExt, channel::mpsc};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const LIBRARY: &str = "libtero_on_device.dylib";

type Reply = extern "C" fn(*mut c_void, c_int, *const c_char);

/// The library's functions.
struct Bridge {
    availability: extern "C" fn() -> c_int,
    start: extern "C" fn(*const c_char, *const c_char, *mut c_void, Reply) -> *mut c_void,
    release: extern "C" fn(*mut c_void),
}

/// The library, opened once and kept for the life of the app.
fn bridge() -> Option<&'static Bridge> {
    static BRIDGE: OnceLock<Option<Bridge>> = OnceLock::new();
    BRIDGE
        .get_or_init(|| places().iter().find_map(|p| Bridge::open(p)))
        .as_ref()
}

/// Where the library can be: in the app's bundle, or beside the binary
/// (`cargo run`). Always absolute, so nothing else is ever picked up.
fn places() -> Vec<PathBuf> {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| p.parent().map(Path::to_owned))
    else {
        return Vec::new();
    };
    let mut places = vec![dir.join(LIBRARY)];
    if let Some(contents) = dir.parent() {
        places.insert(0, contents.join("Frameworks").join(LIBRARY));
    }
    // Cargo keeps test and example binaries some folders below.
    if cfg!(debug_assertions) {
        places.extend(dir.ancestors().skip(1).map(|up| up.join(LIBRARY)));
    }
    places
}

impl Bridge {
    fn open(path: &Path) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: `path` is a valid C string; the handle is never closed,
        // so what is looked up in it stays valid.
        let library = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if library.is_null() {
            return None;
        }
        let find = |name: &CStr| {
            // SAFETY: `library` is open and `name` is a C string.
            let f = unsafe { libc::dlsym(library, name.as_ptr()) };
            (!f.is_null()).then_some(f)
        };
        let availability = find(c"tero_on_device_availability")?;
        let start = find(c"tero_on_device_start")?;
        let release = find(c"tero_on_device_release")?;
        // SAFETY: the signatures are those of shim/OnDevice.swift.
        unsafe {
            Some(Self {
                availability: std::mem::transmute::<*mut c_void, extern "C" fn() -> c_int>(
                    availability,
                ),
                start: std::mem::transmute::<
                    *mut c_void,
                    extern "C" fn(*const c_char, *const c_char, *mut c_void, Reply) -> *mut c_void,
                >(start),
                release: std::mem::transmute::<*mut c_void, extern "C" fn(*mut c_void)>(release),
            })
        }
    }
}

/// What the library says about the model, as Tero's words for it.
fn read_availability(code: c_int) -> Availability {
    match code {
        0 => Availability::Ready,
        2 => Availability::Unavailable(Unready::TurnedOff),
        3 => Availability::Unavailable(Unready::Preparing),
        4 => Availability::Unavailable(Unready::Unknown),
        _ => Availability::Unavailable(Unready::NotSupported),
    }
}

/// How an answer ended (`Tell` in the library); `None` when it is done.
fn read_end(code: c_int) -> Option<AiError> {
    match code {
        1 => None,
        2 => Some(AiError::Cancelled),
        3 => Some(AiError::TooLong),
        4 => Some(AiError::Refused),
        5 => Some(AiError::Unavailable),
        _ => Some(AiError::Other),
    }
}

/// One answer on its way: the library holds it until the last reply.
struct Answering {
    out: mpsc::UnboundedSender<Result<String, AiError>>,
    /// What has been passed on; the library sends the whole text each time.
    so_far: String,
}

impl Answering {
    /// The part of `whole` that is new.
    fn text(&mut self, whole: &str) {
        match whole.strip_prefix(self.so_far.as_str()) {
            Some("") => {}
            Some(new) => {
                let _ = self.out.unbounded_send(Ok(new.to_owned()));
                self.so_far = whole.to_owned();
            }
            // What was shown can't be taken back.
            None => {
                let _ = self.out.unbounded_send(Err(AiError::Other));
            }
        }
    }
}

extern "C" fn on_reply(context: *mut c_void, tell: c_int, text: *const c_char) {
    let answering = context.cast::<Answering>();
    if tell == 0 {
        // SAFETY: `context` is the box given to `start`, alive until the
        // last reply, and replies come one at a time.
        let (a, text) = unsafe { (&mut *answering, CStr::from_ptr(text)) };
        a.text(&text.to_string_lossy());
        return;
    }
    // SAFETY: the last reply: the box comes back to be dropped, which
    // ends the stream.
    let a = unsafe { Box::from_raw(answering) };
    if let Some(e) = read_end(tell) {
        let _ = a.out.unbounded_send(Err(e));
    }
}

/// Stops and frees the library's side when the stream is dropped.
struct Handle {
    raw: *mut c_void,
    release: extern "C" fn(*mut c_void),
}

// SAFETY: the handle is only released, once, and the library may be told
// from any thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        (self.release)(self.raw);
    }
}

/// The system's model on this Mac.
#[derive(Debug, Default)]
pub struct OnDevice;

#[async_trait::async_trait]
impl Provider for OnDevice {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OnDevice
    }

    async fn availability(&self) -> Availability {
        // Opening the library the first time reads the disk.
        tokio::task::spawn_blocking(|| match bridge() {
            Some(b) => read_availability((b.availability)()),
            None => Availability::Unavailable(Unready::NotSupported),
        })
        .await
        .unwrap_or(Availability::Unavailable(Unready::NotSupported))
    }

    fn generate(&self, prompt: Prompt) -> BoxStream<'static, Result<String, AiError>> {
        let failed = |e| stream::iter([Err(e)]).boxed();
        let Some(bridge) = bridge() else {
            return failed(AiError::Unavailable);
        };
        // Cleaned text holds no NUL; were one there, nothing is sent.
        let (Ok(system), Ok(user)) = (CString::new(prompt.system), CString::new(prompt.user))
        else {
            return failed(AiError::Other);
        };
        let (out, pieces) = mpsc::unbounded();
        let context = Box::into_raw(Box::new(Answering {
            out,
            so_far: String::new(),
        }));
        let handle = Handle {
            raw: (bridge.start)(system.as_ptr(), user.as_ptr(), context.cast(), on_reply),
            release: bridge.release,
        };
        stream::unfold((pieces, handle), |(mut pieces, handle)| async move {
            let piece = pieces.next().await?;
            Some((piece, (pieces, handle)))
        })
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replies(calls: &[(c_int, &str)]) -> Vec<Result<String, AiError>> {
        let (out, pieces) = mpsc::unbounded();
        let context = Box::into_raw(Box::new(Answering {
            out,
            so_far: String::new(),
        }));
        for (tell, text) in calls {
            let text = CString::new(*text).expect("text");
            on_reply(context.cast(), *tell, text.as_ptr());
        }
        futures::executor::block_on(pieces.collect())
    }

    #[test]
    fn whole_texts_become_the_pieces_between_them() {
        assert_eq!(
            replies(&[
                (0, "df"),
                (0, "df -h"),
                (0, "df -h"),
                (0, "df -h\nx"),
                (1, "")
            ]),
            vec![Ok("df".into()), Ok(" -h".into()), Ok("\nx".into())]
        );
    }

    #[test]
    fn an_end_that_is_not_done_is_its_error() {
        assert_eq!(
            replies(&[(0, "a"), (3, "")]),
            vec![Ok("a".into()), Err(AiError::TooLong)]
        );
        assert_eq!(replies(&[(4, "")]), vec![Err(AiError::Refused)]);
        assert_eq!(replies(&[(5, "")]), vec![Err(AiError::Unavailable)]);
    }

    #[test]
    fn text_already_shown_is_never_rewritten() {
        assert_eq!(
            replies(&[(0, "rm a"), (0, "ls"), (1, "")]),
            vec![Ok("rm a".into()), Err(AiError::Other)]
        );
    }

    #[test]
    fn every_reason_the_model_is_not_ready_is_told_apart() {
        assert_eq!(read_availability(0), Availability::Ready);
        assert_eq!(
            read_availability(2),
            Availability::Unavailable(Unready::TurnedOff)
        );
        assert_eq!(
            read_availability(3),
            Availability::Unavailable(Unready::Preparing)
        );
        assert_eq!(
            read_availability(1),
            Availability::Unavailable(Unready::NotSupported)
        );
        assert_eq!(
            read_availability(4),
            Availability::Unavailable(Unready::Unknown)
        );
    }

    /// Asks the real model, where there is one ready. Run by hand after
    /// `scripts/build-on-device.sh target/debug`.
    #[tokio::test]
    #[ignore]
    async fn the_real_model_answers() {
        use crate::{
            CancelToken, Event, HostFacts, Part, Ran, Source, Task, TaskKind, Turn, prepare,
        };
        println!("{:?}", OnDevice.availability().await);
        let text = |s: &str| prepare(s, Source::Output, Default::default()).expect("text");
        let host = HostFacts {
            label: "web-1".into(),
            os: Some("Ubuntu 24.04".into()),
            shell: Some("bash".into()),
            named: vec![],
        };
        let of = |kind, turns: Vec<Turn>| {
            let mut t = Task::new(kind, text("Is nginx up?"), host.clone());
            turns.into_iter().for_each(|turn| {
                t.thread.push(turn);
            });
            t
        };
        let failed = Turn::Ran(Ran {
            command: Some(text("sudo systemctl restart ngnix")),
            folder: None,
            output: Part::Whole(text(
                "Failed to restart ngnix.service: Unit ngnix.service not found.",
            )),
            exit: Some(5),
            suggested: false,
            on: None,
        });
        let why = Turn::Asked {
            words: text("Why did this fail?"),
            lines: Part::None,
        };
        let fix = of(TaskKind::Fix, vec![failed, why]);
        let line = Turn::Asked {
            words: text("Explain 1 line"),
            lines: Part::Whole(text("12:04:55 ERROR upstream timed out: billing-svc")),
        };
        let explain = of(TaskKind::Explain, vec![line]);
        let ask = Task::new(TaskKind::Ask, text("show free disk space"), host);
        for task in [ask, fix, explain] {
            let start = std::time::Instant::now();
            let mut events = crate::run(std::sync::Arc::new(OnDevice), task, CancelToken::new());
            let mut first = None;
            while let Some(e) = events.next().await {
                match e {
                    Event::Started => {}
                    Event::Text(_) => {
                        first.get_or_insert(start.elapsed());
                    }
                    end => println!("first {first:?}, all {:?}\n{end:#?}", start.elapsed()),
                }
            }
        }
    }
}

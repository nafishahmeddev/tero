//! A task from start to answer: availability, prompt, the provider's
//! stream with its timeouts and cancellation, then the answer read and
//! rated.

use crate::provider::{Availability, CancelToken, Provider};
use crate::{AiError, Event, Task, parse, prompt};
use futures::stream::{self, BoxStream};
use futures::{Stream, StreamExt};
use std::sync::Arc;
use tokio::time::{Instant, timeout_at};

/// Runs `task` on `provider`: `Started`, the answer so far as it grows,
/// then `Done` or `Failed`. `cancel` stops it between pieces.
pub fn run(
    provider: Arc<dyn Provider>,
    task: Task,
    cancel: CancelToken,
) -> BoxStream<'static, Event> {
    let started = stream::once(async { Event::Started });
    let rest = stream::once(async move {
        if provider.availability().await != Availability::Ready {
            return stream::iter([Event::Failed(AiError::Unavailable)]).boxed();
        }
        let (first, whole) = provider.kind().timeouts();
        let task = task.fit(provider.kind().room());
        let pieces = provider.generate(prompt::build(&task));
        let start = Instant::now();
        answer(
            pieces,
            start + first,
            start + whole,
            cancel,
            task.host.named,
        )
        .boxed()
    })
    .flatten();
    started.chain(rest).boxed()
}

struct State<S> {
    pieces: S,
    text: String,
    got_any: bool,
    first_by: Instant,
    whole_by: Instant,
    cancel: CancelToken,
    named: Vec<String>,
    done: bool,
}

fn answer<S>(
    pieces: S,
    first_by: Instant,
    whole_by: Instant,
    cancel: CancelToken,
    named: Vec<String>,
) -> impl Stream<Item = Event>
where
    S: Stream<Item = Result<String, AiError>> + Unpin + Send,
{
    let state = State {
        pieces,
        text: String::new(),
        got_any: false,
        first_by,
        whole_by,
        cancel,
        named,
        done: false,
    };
    stream::unfold(state, |mut s| async move {
        if s.done {
            return None;
        }
        if s.cancel.is_cancelled() {
            s.done = true;
            return Some((Event::Failed(AiError::Cancelled), s));
        }
        let by = if s.got_any { s.whole_by } else { s.first_by };
        let event = match timeout_at(by, s.pieces.next()).await {
            Err(_) => {
                s.done = true;
                Event::Failed(AiError::Slow)
            }
            Ok(None) => {
                s.done = true;
                match parse::answer(&s.text, &s.named) {
                    Ok(answer) => Event::Done(answer),
                    Err(e) => Event::Failed(e),
                }
            }
            Ok(Some(Err(e))) => {
                s.done = true;
                Event::Failed(e)
            }
            Ok(Some(Ok(piece))) => {
                if s.cancel.is_cancelled() {
                    s.done = true;
                    Event::Failed(AiError::Cancelled)
                } else {
                    s.got_any = true;
                    s.text.push_str(&piece);
                    Event::Text(parse::so_far(&s.text))
                }
            }
        };
        Some((event, s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{AiPolicy, Source, prepare};
    use crate::danger::Level;
    use crate::provider::fake::{Fake, Script};
    use crate::provider::{ProviderKind, Unready};
    use crate::{HostFacts, TaskKind, Turn};
    use std::time::Duration;

    fn ask(words: &str) -> Task {
        let words = prepare(words, Source::Line, AiPolicy::Allow).expect("prepared");
        Task::new(TaskKind::Ask, words, HostFacts::default())
    }

    /// A question about `lines`.
    fn about(lines: &str) -> Turn {
        Turn::Asked {
            words: prepare("what?", Source::Line, AiPolicy::Allow).expect("prepared"),
            lines: prepare(lines, Source::Selection, AiPolicy::Allow)
                .ok()
                .into(),
        }
    }

    async fn events(p: Arc<dyn Provider>, task: Task, cancel: CancelToken) -> Vec<Event> {
        run(p, task, cancel).collect().await
    }

    #[tokio::test]
    async fn an_answer_streams_then_arrives_rated() {
        let fake = Arc::new(Fake::answering(
            "Deletes the folder.\n\n```sh\nrm -rf build\n```",
        ));
        let ev = events(fake, ask("delete build"), CancelToken::new()).await;
        assert_eq!(ev.first(), Some(&Event::Started));
        assert!(matches!(ev[1], Event::Text(_)));
        let Some(Event::Done(a)) = ev.last() else {
            panic!("{ev:?}")
        };
        assert_eq!(a.text, "Deletes the folder.");
        let step = a.command.as_ref().expect("a command");
        assert_eq!(step.line, "rm -rf build");
        assert_eq!(step.danger.level, Level::Danger);
    }

    #[tokio::test]
    async fn the_prompt_sent_holds_only_prepared_text() {
        let fake = Arc::new(Fake::answering("ls\nLists."));
        let mut task = ask("what is this?");
        task.thread.push(about("token=abcdefgh1234"));
        let _ = events(fake.clone(), task, CancelToken::new()).await;
        let prompts = fake.prompts.lock().expect("prompts");
        assert!(prompts[0].user.contains("token=‹secret›"));
        assert!(!prompts[0].user.contains("abcdefgh1234"));
    }

    #[tokio::test]
    async fn an_unavailable_model_fails_at_once() {
        let fake = Arc::new(Fake::answering("x").unavailable(Unready::Preparing));
        let ev = events(fake, ask("x"), CancelToken::new()).await;
        assert_eq!(
            ev,
            vec![Event::Started, Event::Failed(AiError::Unavailable)]
        );
    }

    #[tokio::test]
    async fn an_empty_answer_is_none() {
        let fake = Arc::new(Fake::answering(" "));
        let ev = events(fake, ask("x"), CancelToken::new()).await;
        assert_eq!(ev.last(), Some(&Event::Failed(AiError::Refused)));
    }

    #[tokio::test]
    async fn a_small_model_is_given_no_more_than_it_can_read() {
        let fake = Arc::new(Fake::answering("ok"));
        let mut task = ask("what is this?");
        let long = "a b c d\n".repeat(1900);
        task.thread.push(about(&long));
        task.thread.push(about(&long));
        let _ = events(fake.clone(), task, CancelToken::new()).await;
        let sent = fake.prompts.lock().expect("prompts")[0].user.len();
        assert!(sent < ProviderKind::OnDevice.room() + 1024, "{sent}");
    }

    #[tokio::test]
    async fn a_provider_error_ends_the_task() {
        let fake = Arc::new(Fake::new(Script::Fail {
            pieces: vec!["df".into()],
            error: AiError::Offline,
        }));
        let ev = events(fake, ask("x"), CancelToken::new()).await;
        assert_eq!(ev.last(), Some(&Event::Failed(AiError::Offline)));
    }

    #[tokio::test]
    async fn cancelling_stops_between_pieces() {
        let cancel = CancelToken::new();
        let fake = Arc::new(Fake::answering("a b c d\nnote"));
        let mut s = run(fake, ask("x"), cancel.clone());
        assert_eq!(s.next().await, Some(Event::Started));
        assert!(matches!(s.next().await, Some(Event::Text(_))));
        cancel.cancel();
        assert_eq!(s.next().await, Some(Event::Failed(AiError::Cancelled)));
        assert_eq!(s.next().await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn silence_past_the_first_text_limit_is_slow() {
        let fake = Arc::new(Fake::new(Script::Silent).kind(ProviderKind::OnDevice));
        let ev = events(fake, ask("x"), CancelToken::new()).await;
        assert_eq!(ev.last(), Some(&Event::Failed(AiError::Slow)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_stream_is_cut_at_the_whole_answer_limit() {
        // On-device: first text by 5 s, whole answer by 30 s.
        let fake = Arc::new(Fake::new(Script::Answer {
            pieces: vec!["x ".into(); 40],
            gap: Duration::from_secs(1),
        }));
        let ev = events(fake, ask("x"), CancelToken::new()).await;
        assert_eq!(ev.last(), Some(&Event::Failed(AiError::Slow)));
        let texts = ev.iter().filter(|e| matches!(e, Event::Text(_))).count();
        assert!((28..=30).contains(&texts), "{texts}");
    }

    #[test]
    fn cloud_kinds_are_the_ones_that_leave_the_computer() {
        assert!(!ProviderKind::OnDevice.is_cloud());
        assert!(!ProviderKind::LocalServer.is_cloud());
        assert!(ProviderKind::Anthropic.is_cloud());
        assert!(ProviderKind::CloudCompatible.is_cloud());
    }
}

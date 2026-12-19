//! A model over HTTP: one streaming request per question. What is said
//! to each service, and how its events read, is a [`Wire`]'s.
//!
//! Nothing connects before the first question, no connection is kept
//! after an answer, redirects are not followed (a key goes only to the
//! address it was saved for), and dropping the stream closes the
//! connection, which stops the model.

use super::address::Address;
use super::anthropic::Anthropic;
use super::openai::OpenAi;
use super::sse::Events;
use super::{Availability, KeySource, Provider, ProviderKind, Unready};
use crate::AiError;
use crate::prompt::Prompt;
use futures::stream::{self, BoxStream};
use futures::{StreamExt, TryStreamExt};
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// How one kind of service is spoken to.
pub trait Wire: Send + Sync {
    /// Where questions go, under the server's address.
    fn path(&self) -> &'static str;
    fn headers(&self, key: Option<&str>) -> Vec<(&'static str, String)>;
    fn body(&self, model: &str, prompt: &Prompt) -> serde_json::Value;
    /// What one event of the answer says.
    fn read(&self, data: &str) -> Result<Step, AiError>;
}

/// What one event adds to the answer.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    /// The answer is whole.
    pub done: bool,
}

impl Step {
    pub fn text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            done: false,
        }
    }
    pub fn end() -> Self {
        Self {
            text: String::new(),
            done: true,
        }
    }
}

type HttpClient = Client<HttpsConnector<HttpConnector>, Full<Bytes>>;

/// The client and the key, each made or read once, when first needed.
struct Shared {
    key_source: Option<KeySource>,
    key: Mutex<Option<String>>,
    client: Mutex<Option<HttpClient>>,
}

impl Shared {
    /// The key, if one is needed and saved. Blocks on the keychain.
    fn key(&self) -> Option<String> {
        let mut key = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if key.is_none() {
            *key = self
                .key_source
                .as_ref()
                .and_then(|read| read())
                .filter(|k| !k.is_empty());
        }
        key.clone()
    }

    /// Blocks while it reads the system's certificates.
    #[expect(
        deprecated,
        reason = "ring has no post-quantum key exchange; SSH already brings \
                  ring, and a second cipher library isn't worth its size"
    )]
    fn client(&self) -> Result<HttpClient, AiError> {
        let mut client = self.client.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = &*client {
            return Ok(c.clone());
        }
        let connector = HttpsConnectorBuilder::new()
            .with_provider_and_native_roots(rustls::crypto::ring::default_provider())
            .map_err(|_| AiError::Other)?
            .https_or_http()
            .enable_http1()
            .build();
        let made = Client::builder(TokioExecutor::new())
            .pool_max_idle_per_host(0)
            .build(connector);
        Ok(client.insert(made).clone())
    }
}

pub struct Http {
    kind: ProviderKind,
    address: Address,
    model: String,
    wire: Arc<dyn Wire>,
    shared: Arc<Shared>,
}

impl Http {
    pub fn new(
        kind: ProviderKind,
        address: Address,
        model: String,
        key_source: Option<KeySource>,
    ) -> Self {
        let wire: Arc<dyn Wire> = match kind {
            ProviderKind::Anthropic => Arc::new(Anthropic),
            _ => Arc::new(OpenAi),
        };
        Self {
            kind,
            address,
            model,
            wire,
            shared: Arc::new(Shared {
                key_source,
                key: Mutex::new(None),
                client: Mutex::new(None),
            }),
        }
    }
}

#[async_trait::async_trait]
impl Provider for Http {
    fn kind(&self) -> ProviderKind {
        self.kind
    }

    /// Whether it is set up. Nothing is sent to find out: a server that
    /// doesn't answer says so when it is asked something. The key and the
    /// certificates are read here, so the first question needn't wait.
    async fn availability(&self) -> Availability {
        let keyed = self.shared.key_source.is_none() || {
            let shared = self.shared.clone();
            blocking(move || {
                let _ = shared.client();
                shared.key()
            })
            .await
            .is_ok_and(|k| k.is_some())
        };
        if keyed && !self.model.trim().is_empty() {
            Availability::Ready
        } else {
            Availability::Unavailable(Unready::NotSetUp)
        }
    }

    fn generate(&self, prompt: Prompt) -> BoxStream<'static, Result<String, AiError>> {
        let wire = self.wire.clone();
        let shared = self.shared.clone();
        let to = self.address.join(wire.path());
        let body = wire.body(self.model.trim(), &prompt).to_string();
        stream::once(async move {
            let (key, client) = blocking(move || (shared.key(), shared.client())).await?;
            let request = request(&to, &wire.headers(key.as_deref()), body)?;
            let response = client?
                .request(request)
                .await
                .map_err(|_| AiError::Offline)?;
            Ok::<_, AiError>(pieces(wire, accepted(response).await?))
        })
        .try_flatten()
        .boxed()
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, AiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| AiError::Other)
}

fn request(
    to: &str,
    headers: &[(&'static str, String)],
    body: String,
) -> Result<Request<Full<Bytes>>, AiError> {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(to)
        .header(CONTENT_TYPE, "application/json")
        .header("accept", "text/event-stream")
        .header("user-agent", "tero");
    for (name, value) in headers {
        // The only value a person types is the key.
        let mut value = HeaderValue::from_str(value.trim()).map_err(|_| AiError::Auth)?;
        value.set_sensitive(true);
        request = request.header(*name, value);
    }
    request
        .body(Full::new(Bytes::from(body)))
        .map_err(|_| AiError::Other)
}

/// The body of an answer, or why the service gave none.
async fn accepted(response: Response<Incoming>) -> Result<Incoming, AiError> {
    let status = response.status();
    if !status.is_success() {
        return Err(status_error(status.as_u16()));
    }
    // A page or a plain document: something else lives at this address.
    let other = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|t| t.to_str().ok())
        .is_some_and(|t| t.starts_with("text/html") || t.starts_with("application/json"));
    if other {
        return Err(AiError::NotFound);
    }
    Ok(response.into_body())
}

/// What a service means by an HTTP status.
pub fn status_error(status: u16) -> AiError {
    match status {
        401 | 403 => AiError::Auth,
        402 | 429 | 503 | 529 => AiError::Limit,
        300..=399 | 404 | 405 => AiError::NotFound,
        408 | 504 => AiError::Slow,
        413 => AiError::TooLong,
        _ => AiError::Other,
    }
}

struct Reading {
    wire: Arc<dyn Wire>,
    body: Incoming,
    events: Events,
    waiting: VecDeque<String>,
    done: bool,
}

/// The answer's text out of its body. A body that ends before the
/// service says the answer is whole was cut off, and is an error: half a
/// command is never offered as one.
fn pieces(
    wire: Arc<dyn Wire>,
    body: Incoming,
) -> impl futures::Stream<Item = Result<String, AiError>> + Send {
    let reading = Reading {
        wire,
        body,
        events: Events::default(),
        waiting: VecDeque::new(),
        done: false,
    };
    stream::try_unfold(reading, |mut r| async move {
        loop {
            if r.done {
                return Ok(None);
            }
            while let Some(event) = r.waiting.pop_front() {
                let step = r.wire.read(&event)?;
                r.done = step.done;
                if !step.text.is_empty() {
                    return Ok(Some((step.text, r)));
                }
                if r.done {
                    return Ok(None);
                }
            }
            let frame = match r.body.frame().await {
                Some(Ok(frame)) => frame,
                Some(Err(_)) | None => return Err(AiError::Offline),
            };
            if let Some(data) = frame.data_ref() {
                r.waiting.extend(r.events.feed(data)?);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    const CHAT: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"df \"}}]}\n\n\
        data: {\"choices\":[{\"delta\":{\"content\":\"-h\"}}]}\n\n\
        data: [DONE]\n\n";

    fn head(status: &str) -> String {
        format!("HTTP/1.1 {status}\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n")
    }

    /// Reads one whole request: its head in lower case, and its body.
    async fn read_request(s: &mut TcpStream) -> (String, String) {
        let mut got = Vec::new();
        let mut buf = [0; 4096];
        loop {
            let n = s.read(&mut buf).await.expect("read");
            assert!(n > 0, "the request was cut off");
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got).into_owned();
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                continue;
            };
            let head = head.to_lowercase();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .and_then(|n| n.parse().ok())
                .expect("length");
            if body.len() >= length {
                return (head, body.to_owned());
            }
        }
    }

    /// A server that answers one request with `answer`, and the request.
    async fn server(answer: String) -> (Address, tokio::task::JoinHandle<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let at = format!("http://{}/v1", listener.local_addr().expect("address"));
        let asked = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.expect("accept");
            let request = read_request(&mut s).await;
            // In small pieces, so events are cut mid-way.
            for piece in answer.as_bytes().chunks(17) {
                s.write_all(piece).await.expect("write");
                s.flush().await.expect("flush");
                tokio::task::yield_now().await;
            }
            request
        });
        (Address::parse(&at).expect("address"), asked)
    }

    fn prompt() -> Prompt {
        Prompt {
            system: "sys".into(),
            user: "disk space".into(),
        }
    }

    fn keyed(key: &'static str) -> Option<KeySource> {
        Some(Box::new(move || Some(key.to_owned())))
    }

    async fn all(p: &Http) -> Vec<Result<String, AiError>> {
        p.generate(prompt()).collect().await
    }

    #[tokio::test]
    async fn a_local_server_streams_its_answer_and_is_sent_no_key() {
        let (at, asked) = server(head("200 OK") + CHAT).await;
        let p = Http::new(ProviderKind::LocalServer, at, " llama3.2 ".into(), None);
        assert_eq!(p.availability().await, Availability::Ready);
        assert_eq!(all(&p).await, [Ok("df ".to_owned()), Ok("-h".to_owned())]);
        let (head, body) = asked.await.expect("asked");
        assert!(head.starts_with("post /v1/chat/completions "), "{head}");
        assert!(!head.contains("authorization"));
        let body: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(body["model"], "llama3.2");
        assert_eq!(body["messages"][1]["content"], "disk space");
    }

    #[tokio::test]
    async fn anthropic_streams_its_answer_with_the_key_in_its_header() {
        let answer = "event: message_start\ndata: {\"type\":\"message_start\"}\n\n\
            data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"df -h\"}}\n\n\
            data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\n\
            data: {\"type\":\"message_stop\"}\n\n";
        let (at, asked) = server(head("200 OK") + answer).await;
        let p = Http::new(
            ProviderKind::Anthropic,
            at,
            "claude-opus-5-5".into(),
            keyed("made-up"),
        );
        assert_eq!(all(&p).await, [Ok("df -h".to_owned())]);
        let (head, body) = asked.await.expect("asked");
        assert!(head.starts_with("post /v1/messages "), "{head}");
        assert!(head.contains("x-api-key: made-up"));
        assert!(head.contains("anthropic-version: 2026-10-21"));
        assert!(!body.contains("made-up"));
    }

    #[tokio::test]
    async fn a_service_is_sent_its_key_as_a_bearer() {
        let (at, asked) = server(head("200 OK") + CHAT).await;
        let p = Http::new(
            ProviderKind::CloudCompatible,
            at,
            "m".into(),
            keyed("made-up"),
        );
        assert_eq!(all(&p).await.len(), 2);
        let (head, _) = asked.await.expect("asked");
        assert!(head.contains("authorization: bearer made-up"));
    }

    #[tokio::test]
    async fn each_refusal_has_its_own_error() {
        for (status, error) in [
            ("401 Unauthorized", AiError::Auth),
            ("404 Not Found", AiError::NotFound),
            ("429 Too Many Requests", AiError::Limit),
            ("413 Payload Too Large", AiError::TooLong),
            ("500 Internal Server Error", AiError::Other),
            // Never followed: the key is for the first address only.
            (
                "302 Found\r\nlocation: http://127.0.0.1:1/",
                AiError::NotFound,
            ),
        ] {
            let (at, _asked) = server(head(status)).await;
            let p = Http::new(ProviderKind::LocalServer, at, "m".into(), None);
            assert_eq!(all(&p).await, [Err(error)], "{status}");
        }
    }

    #[tokio::test]
    async fn a_web_page_at_the_address_is_not_a_model() {
        let page = "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nconnection: close\r\n\r\n<html>";
        let (at, _asked) = server(page.to_owned()).await;
        let p = Http::new(ProviderKind::LocalServer, at, "m".into(), None);
        assert_eq!(all(&p).await, [Err(AiError::NotFound)]);
    }

    #[tokio::test]
    async fn an_answer_cut_off_is_an_error_not_an_answer() {
        let cut = CHAT.replace("data: [DONE]\n\n", "");
        let (at, _asked) = server(head("200 OK") + &cut).await;
        let p = Http::new(ProviderKind::LocalServer, at, "m".into(), None);
        assert_eq!(all(&p).await.last(), Some(&Err(AiError::Offline)));
    }

    #[tokio::test]
    async fn nobody_at_the_address_is_offline() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let at = format!("http://{}/v1", listener.local_addr().expect("address"));
        drop(listener);
        let at = Address::parse(&at).expect("address");
        let p = Http::new(ProviderKind::LocalServer, at, "m".into(), None);
        assert_eq!(all(&p).await, [Err(AiError::Offline)]);
    }

    #[tokio::test]
    async fn dropping_the_answer_closes_the_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let at = format!("http://{}/v1", listener.local_addr().expect("address"));
        let closed = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.expect("accept");
            read_request(&mut s).await;
            let first = head("200 OK") + CHAT.split_inclusive("\n\n").next().expect("event");
            s.write_all(first.as_bytes()).await.expect("write");
            // Says nothing more: the next thing read is the close.
            s.read(&mut [0; 1]).await
        });
        let at = Address::parse(&at).expect("address");
        let p = Http::new(ProviderKind::LocalServer, at, "m".into(), None);
        let mut answer = p.generate(prompt());
        assert_eq!(answer.next().await, Some(Ok("df ".to_owned())));
        drop(answer);
        let end = tokio::time::timeout(Duration::from_secs(5), closed)
            .await
            .expect("closed in time")
            .expect("joined");
        assert!(matches!(end, Ok(0) | Err(_)), "{end:?}");
    }

    #[tokio::test]
    async fn without_a_key_or_a_model_it_is_not_set_up() {
        let at = || Address::parse("http://localhost:1/v1").expect("address");
        let not = Availability::Unavailable(Unready::NotSetUp);
        let no_key = Http::new(
            ProviderKind::CloudCompatible,
            at(),
            "m".into(),
            Some(Box::new(|| None)),
        );
        assert_eq!(no_key.availability().await, not);
        let no_model = Http::new(ProviderKind::LocalServer, at(), " ".into(), None);
        assert_eq!(no_model.availability().await, not);
    }

    #[test]
    fn a_key_that_cannot_be_a_header_is_a_bad_key() {
        let headers = [("x-api-key", "a\nb".to_owned())];
        assert_eq!(
            request("https://x.example/v1", &headers, String::new()).err(),
            Some(AiError::Auth)
        );
    }

    /// Over the internet, with a key that is not one: proves TLS and the
    /// refusal. Run by hand.
    #[tokio::test]
    #[ignore]
    async fn the_real_service_refuses_a_made_up_key() {
        let at = Address::parse(super::super::address::ANTHROPIC).expect("address");
        let p = Http::new(
            ProviderKind::Anthropic,
            at,
            "claude-opus-5-5".into(),
            keyed("made-up"),
        );
        assert_eq!(all(&p).await, [Err(AiError::Auth)]);
    }
}

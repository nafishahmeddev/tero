//! Anthropic's Messages API: the request, and what each event of its
//! answer says.

use super::http::{Step, Wire, status_error};
use crate::AiError;
use crate::prompt::Prompt;
use serde_json::{Value, json};

const VERSION: &str = "2026-10-21";

/// Room for the model's thinking and the few lines it answers with.
const MAX_TOKENS: u32 = 8192;

pub struct Anthropic;

impl Wire for Anthropic {
    fn path(&self) -> &'static str {
        "messages"
    }

    fn headers(&self, key: Option<&str>) -> Vec<(&'static str, String)> {
        let mut h = vec![("anthropic-version", VERSION.to_owned())];
        h.extend(key.map(|k| ("x-api-key", k.to_owned())));
        h
    }

    fn body(&self, model: &str, prompt: &Prompt) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": MAX_TOKENS,
            "stream": true,
            "system": prompt.system,
            "messages": [{ "role": "user", "content": prompt.user }],
        });
        if takes_effort(model) {
            // A few lines, wanted at once.
            body["output_config"] = json!({ "effort": "low" });
        }
        body
    }

    fn read(&self, data: &str) -> Result<Step, AiError> {
        let v: Value = serde_json::from_str(data).map_err(|_| AiError::Other)?;
        match v["type"].as_str() {
            Some("content_block_delta") if v["delta"]["type"] == "text_delta" => {
                Ok(Step::text(v["delta"]["text"].as_str().unwrap_or_default()))
            }
            Some("message_delta") => match v["delta"]["stop_reason"].as_str() {
                Some("refusal") => Err(AiError::Refused),
                // Cut short: half a command is never offered.
                Some("max_tokens") => Err(AiError::Other),
                Some("model_context_window_exceeded") => Err(AiError::TooLong),
                _ => Ok(Step::default()),
            },
            Some("message_stop") => Ok(Step::end()),
            Some("error") => Err(named_error(v["error"]["type"].as_str())),
            // Thinking, pings and whatever is added later.
            _ => Ok(Step::default()),
        }
    }
}

/// Models from before the effort setting refuse a request that has it.
fn takes_effort(model: &str) -> bool {
    const BEFORE: [&str; 6] = [
        "claude-3",
        "claude-haiku-4",
        "claude-sonnet-4-5",
        "claude-sonnet-4-2",
        "claude-opus-4-1",
        "claude-opus-4-2",
    ];
    !BEFORE.iter().any(|old| model.starts_with(old))
}

/// An error that came after the answer had begun.
fn named_error(name: Option<&str>) -> AiError {
    let status = match name {
        Some("authentication_error") => 401,
        Some("billing_error") => 402,
        Some("permission_error") => 403,
        Some("not_found_error") => 404,
        Some("request_too_large") => 413,
        Some("rate_limit_error") => 429,
        Some("timeout_error") => 504,
        Some("overloaded_error") => 529,
        _ => 500,
    };
    status_error(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompt() -> Prompt {
        Prompt {
            system: "s".into(),
            user: "u".into(),
        }
    }

    #[test]
    fn the_request_holds_the_prompt_and_streams() {
        let b = Anthropic.body("claude-opus-5-5", &prompt());
        assert_eq!(b["system"], "s");
        assert_eq!(b["messages"], json!([{ "role": "user", "content": "u" }]));
        assert_eq!(b["stream"], true);
        assert_eq!(b["output_config"]["effort"], "low");
        for refused in ["temperature", "top_p", "thinking"] {
            assert!(b.get(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn older_models_are_not_sent_an_effort() {
        for old in ["claude-haiku-4-5", "claude-sonnet-4-5", "claude-3-7-sonnet"] {
            assert!(
                Anthropic
                    .body(old, &prompt())
                    .get("output_config")
                    .is_none()
            );
        }
        for new in ["claude-haiku-5-5", "claude-sonnet-4-6", "claude-opus-4-8"] {
            assert!(takes_effort(new), "{new}");
        }
    }

    #[test]
    fn only_the_answers_own_text_is_read() {
        let thinking =
            r#"{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"hm"}}"#;
        assert_eq!(Anthropic.read(thinking), Ok(Step::default()));
        assert_eq!(Anthropic.read(r#"{"type":"ping"}"#), Ok(Step::default()));
        let text = r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"ls"}}"#;
        assert_eq!(Anthropic.read(text), Ok(Step::text("ls")));
        assert_eq!(
            Anthropic.read(r#"{"type":"message_stop"}"#),
            Ok(Step::end())
        );
    }

    #[test]
    fn an_answer_refused_or_cut_short_is_an_error() {
        let stop = |why: &str| {
            Anthropic.read(&format!(
                r#"{{"type":"message_delta","delta":{{"stop_reason":"{why}"}}}}"#
            ))
        };
        assert_eq!(stop("refusal"), Err(AiError::Refused));
        assert_eq!(stop("max_tokens"), Err(AiError::Other));
        assert_eq!(stop("end_turn"), Ok(Step::default()));
        let late = r#"{"type":"error","error":{"type":"overloaded_error","message":"x"}}"#;
        assert_eq!(Anthropic.read(late), Err(AiError::Limit));
    }
}

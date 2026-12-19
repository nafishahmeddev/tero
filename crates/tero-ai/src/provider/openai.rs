//! The chat completions API that local servers and most services speak:
//! the request, and what each event of its answer says.

use super::http::{Step, Wire, status_error};
use crate::AiError;
use crate::prompt::Prompt;
use serde_json::{Value, json};

pub struct OpenAi;

impl Wire for OpenAi {
    fn path(&self) -> &'static str {
        "chat/completions"
    }

    fn headers(&self, key: Option<&str>) -> Vec<(&'static str, String)> {
        key.map(|k| ("authorization", format!("Bearer {k}")))
            .into_iter()
            .collect()
    }

    fn body(&self, model: &str, prompt: &Prompt) -> Value {
        // Only what every server takes: limits and effort are spelled
        // differently from one to the next.
        json!({
            "model": model,
            "stream": true,
            "messages": [
                { "role": "system", "content": prompt.system },
                { "role": "user", "content": prompt.user },
            ],
        })
    }

    fn read(&self, data: &str) -> Result<Step, AiError> {
        if data.trim() == "[DONE]" {
            return Ok(Step::end());
        }
        let v: Value = serde_json::from_str(data).map_err(|_| AiError::Other)?;
        if let Some(error) = v.get("error").filter(|e| !e.is_null()) {
            let status = error["code"].as_u64().and_then(|c| u16::try_from(c).ok());
            return Err(match error["code"].as_str() {
                Some("context_length_exceeded") => AiError::TooLong,
                _ => status_error(status.unwrap_or(500)),
            });
        }
        let choice = &v["choices"][0];
        let done = match choice["finish_reason"].as_str() {
            Some("content_filter") => return Err(AiError::Refused),
            // Cut short: half a command is never offered.
            Some("length") => return Err(AiError::Other),
            Some(_) => true,
            None => false,
        };
        Ok(Step {
            text: choice["delta"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            done,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_holds_the_prompt_and_streams() {
        let b = OpenAi.body(
            "llama3.2",
            &Prompt {
                system: "s".into(),
                user: "u".into(),
            },
        );
        assert_eq!(b["model"], "llama3.2");
        assert_eq!(b["stream"], true);
        assert_eq!(b["messages"][0]["content"], "s");
        assert_eq!(b["messages"][1]["content"], "u");
    }

    #[test]
    fn a_key_goes_only_when_there_is_one() {
        assert!(OpenAi.headers(None).is_empty());
        assert_eq!(
            OpenAi.headers(Some("k")),
            [("authorization", "Bearer k".to_owned())]
        );
    }

    #[test]
    fn events_are_read_as_text_an_end_or_an_error() {
        let read = |d: &str| OpenAi.read(d);
        assert_eq!(
            read(r#"{"choices":[{"delta":{"content":"ls"},"finish_reason":null}]}"#),
            Ok(Step::text("ls"))
        );
        // Some servers put the last word and the end in one event.
        assert_eq!(
            read(r#"{"choices":[{"delta":{"content":"."},"finish_reason":"stop"}]}"#),
            Ok(Step {
                text: ".".into(),
                done: true
            })
        );
        assert_eq!(read("[DONE]"), Ok(Step::end()));
        // Usage, after the last choice.
        assert_eq!(read(r#"{"choices":[]}"#), Ok(Step::default()));
        let ended = |why: &str| {
            read(&format!(
                r#"{{"choices":[{{"delta":{{}},"finish_reason":"{why}"}}]}}"#
            ))
        };
        assert_eq!(ended("length"), Err(AiError::Other));
        assert_eq!(ended("content_filter"), Err(AiError::Refused));
        assert_eq!(
            read(r#"{"error":{"code":"context_length_exceeded"}}"#),
            Err(AiError::TooLong)
        );
        assert_eq!(read(r#"{"error":{"code":429}}"#), Err(AiError::Limit));
        assert_eq!(read("<html>"), Err(AiError::Other));
    }
}

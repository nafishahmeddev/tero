//! One record per send, kept in the open safe: what kind of task, to
//! which kind of model, how much, and how it ended. Never the text.

use crate::{ProviderKind, TaskKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Answered,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    /// Seconds since 1970, UTC.
    pub at: u64,
    /// The host's id in the safe.
    pub host: String,
    pub task: TaskKind,
    pub provider: ProviderKind,
    pub bytes_sent: usize,
    pub masked: usize,
    pub outcome: Outcome,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_holds_no_text() {
        let r = Record {
            at: 1_797_600_000,
            host: "h1".into(),
            task: TaskKind::Explain,
            provider: ProviderKind::OnDevice,
            bytes_sent: 812,
            masked: 2,
            outcome: Outcome::Answered,
        };
        let json = serde_json::to_string(&r).expect("json");
        assert_eq!(
            json,
            r#"{"at":1797600000,"host":"h1","task":"explain","provider":"on_device","bytes_sent":812,"masked":2,"outcome":"answered"}"#
        );
    }
}

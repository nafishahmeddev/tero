//! Server-sent events: the `data` of each event out of a body that
//! arrives in pieces cut anywhere.

use crate::AiError;

/// The longest line or event taken; more is not a model talking.
const MAX: usize = 1 << 20;

#[derive(Debug, Default)]
pub struct Events {
    /// The line still arriving.
    line: Vec<u8>,
    /// The event's data so far.
    data: Option<String>,
}

impl Events {
    /// Takes the next piece of the body and returns the events it
    /// completes.
    pub fn feed(&mut self, piece: &[u8]) -> Result<Vec<String>, AiError> {
        let mut done = Vec::new();
        for part in piece.split_inclusive(|b| *b == b'\n') {
            self.line.extend_from_slice(part);
            let held = self.line.len() + self.data.as_ref().map_or(0, String::len);
            if held > MAX {
                return Err(AiError::Other);
            }
            if self.line.ends_with(b"\n") {
                let line = std::mem::take(&mut self.line);
                let line = String::from_utf8_lossy(&line);
                done.extend(self.end_of_line(line.trim_end_matches(['\r', '\n'])));
            }
        }
        Ok(done)
    }

    fn end_of_line(&mut self, line: &str) -> Option<String> {
        if line.is_empty() {
            return self.data.take();
        }
        // Event names, ids and comments say nothing the data doesn't.
        let value = line.strip_prefix("data:")?;
        let value = value.strip_prefix(' ').unwrap_or(value);
        match &mut self.data {
            Some(data) => {
                data.push('\n');
                data.push_str(value);
            }
            None => self.data = Some(value.to_owned()),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str =
        "event: a\r\ndata: {\"t\":\"é\"}\r\n\r\n: ping\n\ndata:one\ndata: two\n\ndata: cut";

    #[test]
    fn events_are_the_same_wherever_the_body_is_cut() {
        let want = vec!["{\"t\":\"é\"}".to_owned(), "one\ntwo".to_owned()];
        for size in 1..=BODY.len() {
            let mut events = Events::default();
            let got: Vec<String> = BODY
                .as_bytes()
                .chunks(size)
                .flat_map(|c| events.feed(c).expect("events"))
                .collect();
            assert_eq!(got, want, "cut every {size} bytes");
        }
    }

    #[test]
    fn a_line_without_end_is_given_up() {
        let mut events = Events::default();
        assert_eq!(events.feed(&vec![b'x'; MAX + 1]), Err(AiError::Other));
    }
}

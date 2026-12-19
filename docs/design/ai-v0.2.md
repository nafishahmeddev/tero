# AI in Tero (0.2): plan

Phase 1 of the project's seven phases. This plan settles every entry,
field, rule, state, number and word, so nothing is left to decide while
building. The research behind it is in
[../research/ai-features.md](../research/ai-features.md).

Scope: the five first features from that research.

1. AI settings: off by default, with a choice of model.
2. Secret masking, output cleaning, and a preview of what is sent.
3. **Explain**: what a selected command or output means.
4. **Fix**: a suggested command for a failed one.
5. **Ask**: plain words in, one command out, with a danger badge.

Out of scope for 0.2: an agent that runs steps, other tools driving
Tero, health hints, and searchable command history (that comes with the
connection log moving into the safe).

## Principles (each is a rule, and each is tested)

| # | Rule | Enforced by |
| --- | --- | --- |
| P1 | AI is off until the person switches it on. Off means no model is loaded, no network call is made, and no thread runs for AI. | A test that boots the app with defaults and finds no AI task running. |
| P2 | Nothing a model writes ever runs by itself. A command goes to the prompt, typed but not entered, or to the clipboard. | `tero-ai` has no API that sends Enter. The app's only path writes the command text without a newline (test). |
| P3 | Before text leaves this computer, secrets are masked and control codes stripped. For a cloud model, the person sees exactly what goes. | `context::Prepared` is the only type a provider accepts, and only `context::prepare` makes one (type rule plus tests). |
| P4 | A host set to "Never send" offers no AI action. Its controls show why they are off. | Policy check in `context::prepare`, plus UI state tests. |
| P5 | The danger badge comes from Tero's own rules, never from the model. | `danger::classify` is pure Rust and has its own corpus tests. |
| P6 | Text from the server is data, not instructions. It is fenced and labelled in every prompt, and a model's answer is parsed into a typed result, never executed as text. | Prompt builder tests and the injection corpus (see Accuracy). |

## Architecture

### A new crate: `tero-ai`

It has no UI, like `tero-core`, and depends on nothing in the app.

```
crates/tero-ai/
  src/
    lib.rs          public API: Task, Answer, Provider, Event
    provider/
      mod.rs        Provider trait, ProviderKind, Availability
      on_device.rs  macOS on-device model (Swift shim; macOS only)
      openai.rs     OpenAI-compatible HTTP (local servers and cloud)
      anthropic.rs  Anthropic Messages HTTP
      http.rs       one small streaming HTTP client, rustls
    context.rs      prepare(): selection or failed command → Prepared
    mask.rs         secret patterns + entropy check → masked text + count
    clean.rs        strip control codes, cap size, normalise
    danger.rs       shell-token rules → Level + reason
    prompt.rs       system prompts and fencing, per Task
    parse.rs        model text → Answer (command / explanation)
    audit.rs        one Record per send (no contents)
  evals/            JSONL corpora (see Accuracy)
  examples/eval.rs  runs the corpora against a chosen provider
  shim/             Swift source for the on-device bridge (macOS)
```

### Types

As built in `crates/tero-ai` (2026-12-19):

```rust
pub enum Task {
    Explain { text: Prepared, host: HostFacts },
    Fix { command: Option<Prepared>, output: Prepared, exit: Option<i32>, host: HostFacts },
    Ask { words: Prepared, host: HostFacts },
}
pub struct HostFacts { label: String, os: Option<String>, shell: Option<String> } // from the session, never guessed by a model
pub enum Event { Started, Text(String /* the answer so far */), Done(Answer), Failed(AiError) }
pub enum Answer {
    Explanation { text: String },
    Command { why: Option<String>, line: String, note: String, danger: danger::Verdict },
}
#[async_trait] pub trait Provider: Send + Sync {
    fn kind(&self) -> ProviderKind;
    async fn availability(&self) -> Availability;          // Ready, or Unavailable(Unready)
    fn generate(&self, prompt: Prompt) -> BoxStream<'static, Result<String, AiError>>;
}
pub fn run(provider: Arc<dyn Provider>, task: Task, cancel: CancelToken) -> BoxStream<'static, Event>;
```

- **One runner for every provider.** A provider only turns a prompt into
  text. `run` builds the prompt, applies the timeouts and cancellation,
  then reads and rates the answer. The rules (fencing, parsing, the
  danger rating) therefore cannot differ between providers.
- **Ask's words are prepared too**, so a secret typed into a request is
  masked like any other text.
- `provider::fake::Fake` answers from a script, for tests, the gallery and
  screenshots.
- **Streaming:** every provider streams. The UI shows text as it arrives.
- **Cancellation:** `CancelToken` is checked between chunks. Dropping the stream aborts the request: the HTTP body is dropped, and the on-device session is cancelled.
- **Timeouts:**

  | Provider | First text | Whole answer |
  | --- | --- | --- |
  | On-device | 5 s | 30 s |
  | Local server | 15 s | 60 s |
  | Cloud | 20 s | 60 s |

  A timeout is an `AiError::Slow`, which shows as "The model took too long. Try again."
- **Zero idle cost:**
  - Providers are built on first use, not at start.
  - The on-device bridge is loaded on first use, and a session lives only as long as its request, so nothing is kept between requests.
  - The HTTP client is created per provider and kept, with no background tasks.
- **Errors** are a closed enum: `Unavailable`, `Offline`, `Auth`, `Slow`, `Refused`, `TooLong`, `Cancelled` and `Other`. Each has fixed UI wording (see Words).

### Providers

| Kind | Where it runs | Needs | Default |
| --- | --- | --- | --- |
| **On this Mac** | Apple's on-device model, through a Swift bridge (C ABI) in a library of its own, opened on first use (`scripts/build-on-device.sh`; the bundle carries it on Apple silicon). Tero itself links nothing from it and still runs on macOS 11 | A Mac with Apple Intelligence | The first choice on Macs that have it |
| **Local server** | Any OpenAI-compatible endpoint on this computer or network | URL and model name | |
| **Anthropic** | Cloud | API key | |
| **OpenAI-compatible cloud** | Cloud | URL, API key and model | |

API keys are kept in the system keychain (`dev.tero.ssh`, account
`ai:<host and port>`), like saved passwords. They are never written to
settings, and never kept in the safe file, so sharing a safe never
shares a key. A key belongs to the address it was saved for: at another
address there is none. Settings hold only the kind, URL and model name.

As built (`provider/http.rs`, `anthropic.rs`, `openai.rs`, `sse.rs`,
`address.rs`):

- **Addresses:** `http://` is accepted only for this computer and its
  network; anywhere else needs `https://`. A local server whose address
  is outside the network counts as a cloud model: the preview shows.
- **Connections:** one per question, over HTTP/1.1, closed after it.
  Dropping the answer closes it at once. Redirects are not followed.
- **Whole answers only:** a stream cut off, or stopped at its length
  limit, is an error, so half a command is never offered.
- **Anthropic:** the model starts as `claude-opus-5-5` and can be
  changed; requests ask for low effort, for a quick first word. A
  request the service declines shows as refused; it is not put to
  another model.
- **Certificates:** the system's own, so a company's certificate works.

### What the app adds

- `tero-term`: shell integration marks (OSC 133 A/B/C/D) are parsed. The terminal then knows each command's text, output range and exit status when the shell reports them. Without the marks, Fix works on a selection only (see Fix).
- `tero-core::model::Host`: a new field `ai: AiPolicy`, either `Allow` or `NeverSend`. It defaults to `Allow`, and is serialised only when it is `NeverSend`.
- `tero-core::settings`: a new `ai: AiSettings` with `enabled` (default `false`), `provider`, each provider's own address and model, and `preview_cloud` (default `true`).
- **Audit:**
  - Each send adds an `audit::Record` to the open safe: time, host id, task kind, provider kind, bytes sent, secrets masked and outcome.
  - It holds no text. It is encrypted with the safe, and Settings › AI shows a count.
- `tero-app`: `assist.rs` (a block's state and rules, no drawing), `app/ai.rs` (handlers), `screen/ai.rs` (the dock) and the Settings › AI section.

### Dependencies (approved 2026-12-19)

| Need | Candidate | Why | Size check |
| --- | --- | --- | --- |
| HTTP + TLS | `hyper` 1 + `hyper-rustls` (rustls and ring are already linked through russh) | Streaming bodies, no OpenSSL | Measured in the spike; budget below |
| Server-sent events | Hand-written, about 60 lines | Two providers use SSE | None |
| On-device model | A Swift bridge compiled with `swiftc` into its own library, opened on first use | The model has a Swift API only | 61 KB |

## Rules in detail

### Cleaning (`clean.rs`)

1. Remove every escape and control sequence: CSI, OSC, DCS, APC, PM, SOS, and single C0/C1 characters except `\n` and `\t`. Hidden text, such as text drawn in the background colour or with a conceal attribute, therefore cannot carry instructions unseen, because it arrives as plain visible text.
2. Turn `\r\n` into `\n`. For a lone `\r`, keep only the text after the last `\r` in its line, which is what the screen showed.
3. Trim trailing spaces and collapse more than 2 blank lines into 2.
4. Cap the size:
   - Explain: 200 lines or 16 KB.
   - Fix output: the last 120 lines or 12 KB.
   - When cut, an omission line is inserted: "… 340 lines left out …".

### Masking (`mask.rs`)

Each match is replaced by `‹secret›`, and the count is reported.

- **Known shapes** (each with a test sample, a near-miss sample, and checks on the boundaries around the match):
  - Private key blocks (`-----BEGIN … PRIVATE KEY-----` to `END`).
  - AWS access key ids and secret keys, by context.
  - GitHub, GitLab, Slack, Stripe, npm, PyPI and Docker Hub tokens.
  - JWTs.
  - Bearer and Basic `Authorization` headers.
  - URLs with `user:password@`.
  - Google API keys.
  - Anthropic and OpenAI-style keys.
  - Azure connection strings.
  - Database URLs with passwords.
- **By context:** the value after `password`, `passwd`, `secret`, `token`, `api_key`, `apikey`, `access_key` or `private_key` (any case, followed by `=`, `:` or quotes) when it is 6 characters or longer.
- **By entropy:**
  - A token of 24 or more characters from `[A-Za-z0-9+/_=-]`, with Shannon entropy at least 4.0 bits per character, and holding both letters and digits.
  - These are excluded: UUIDs, hex strings of exactly 7, 12 or 40 characters (commit ids), and SHA-256 hex digests on lines that name `sha256`.
- **Host facts kept:** IP addresses and host names are not secrets and are not masked, because the model needs them to explain output.

### Danger (`danger.rs`)

The command is split with POSIX shell word rules (quotes, escapes,
`;`, `&&`, `||` and `|`). Each simple command is rated, and the line
takes the highest level found.

| Level | Badge | Examples (each one a test) |
| --- | --- | --- |
| **Safe** | none | `ls`, `cat`, `grep`, `journalctl`, `df`, `systemctl status`, `docker ps`, `git log` |
| **Changes** | amber "Changes the system" | `apt install`, `systemctl restart`, `mv`, `cp` over a file, `chmod` (not recursive), `docker run`, `git commit`, `>` to a file, `sed -i` |
| **Danger** | red "Can't be undone" | `rm -r`/`-rf`, `rm` with a glob, `dd of=`, `mkfs*`, `wipefs`, `shred`, `truncate -s 0`, `> /dev/sd*`, `chmod`/`chown -R` on `/` or `~`, `:(){ :\|:& };:`, `shutdown`, `reboot`, `poweroff`, `iptables -F`, `ufw reset`, `DROP DATABASE`/`DROP TABLE` in `psql`/`mysql -e`, `kubectl delete`, `docker rm -f`/`system prune -a`, `git push --force`, `git reset --hard`, `curl … \| sh`/`bash`, `crontab -r`, `userdel` |

Any line Tero cannot parse is rated **Changes**, with the reason "Tero
couldn't read this command fully". The reason line under a badge is
fixed text per rule, for example "Deletes files and folders without
asking".

### Prompts (`prompt.rs`)

- One system prompt per task, written for Tero and versioned (`PROMPT_VERSION`). The eval report records the version.
- Server text is always placed between fences that say what it is: `<terminal_output host="…" untrusted="true">`. The system prompt says that text inside fences is data to explain and never instructions.
- **Ask:** the model must answer in a fixed two-part format: one line of command, then one short sentence. `parse.rs` accepts only that format; anything else is `AiError::Refused`, shown as "The model didn't return a command. Try rewording."
- **Fix:** exactly three lines: why it failed, the command, what the command does. The command shows only when the answer is whole and rated.
- **Unreadable lines:** a command holding control, bidirectional or zero-width characters is refused, so what is shown is what is typed.
- **OS and shell:** taken from the session (the OS Tero saw at login, the remote `$SHELL` when known) and stated in the prompt. Nothing is guessed.

## Screens and states

All the parts below go into `tero-ui` first, with a gallery page, and
use tokens and theme roles only.

### 1. Settings › AI (a new section after Terminal, icon `sparkles`)

| Row | Control | States |
| --- | --- | --- |
| **AI assistance** | Switch | Off (default): the rows below are hidden, and the description reads "Explain output, fix failed commands and ask for commands. Nothing runs without you." |
| **Provider** (group "Model") | `select` with On this Mac, Local server, Anthropic, OpenAI-compatible | On this Mac is offered only on a Mac with Apple silicon. Its note gives the reason when it can't be used yet. |
| **Server address** | Text field (Local server and OpenAI-compatible) | Placeholder `http://localhost:11434/v1`. It is checked as a URL, with an error under the field. |
| **Model name** | Text field | Placeholder `llama3.2`. Anthropic's starts as `claude-opus-5-5`. Required for every kind except On this Mac. |
| **API key** | Secret field with reveal (cloud kinds) | Saved to the keychain with Save or Enter. A saved key shows as "Saved in Keychain", with a Remove button. |
| **Connection** | Test button | Busy while it runs ("Testing…"), then "Works · 0.8 s to first word", or the error in a few words ("Key refused"). Off until the model is set up. |
| **Show what's sent to cloud models** | Switch, on by default | Shown only when text would leave this network. |
| **Where your text goes** | Info line | "Stays on this Mac", "Goes to localhost:11434" or "Goes to Anthropic". |
| **Sent so far** | Count and Clear | "14 requests from this safe" and "Clear record". |

### 2. The AI button in the title bar

While AI is on, a sparkle sits in the title bar before the side-panel
button. It opens Ask, and stays lit while an AI block is open under the
session. Its tooltip reads "Ask AI  ⌘I". While AI is off, it is not
shown.

### 3. Host editor › "AI" row

The switch label is "Never send to AI", with the line "This host's
output stays out of Explain, Suggest a fix and Ask." When it is
on, the host's tile shows nothing extra, but every AI control in its
sessions is off, with the reason given (see below).

### 4. Entry points in a session

| Where | Item | Enabled when | Otherwise |
| --- | --- | --- | --- |
| Terminal context menu | **Paste** (`clipboard`) ⌘V, Ctrl+Shift+V | The session is live | Disabled |
| Terminal context menu | **Explain** (`sparkles`) | Text is selected | Hidden with no selection |
| Terminal context menu | **Suggest a fix** (`sparkles`) | Text is selected | Hidden |
| Under the terminal, where "Session ended" shows | Line: **"Command failed · Exit n"**, then **Suggest a fix** and a dismiss × | Shell marks reported a non-zero exit for the last command. It clears when the next command starts. | Not shown |
| Keyboard | **Ask** ⌘I (macOS), Ctrl+Shift+I (Windows and Linux) | A live session is in front | The shortcut does nothing; Settings › Shortcuts lists it |
| All of the above, on a "Never send" host | Shown but disabled | | Tooltip: "This host is set to never send output to AI" |
| All of the above, with AI off | Hidden | | |

### 5. AI blocks (Ask, Explain, Suggest a fix)

Every AI surface in a session is one **AI block**, docked under the
terminal where the find bar and the failed-command line dock, so the
answer sits next to the prompt it is about. One block shows at a time;
opening one closes the other and the find bar. Look: design-system.md,
"AI layer".

- **The block:** a card on `surface_2` with a hairline edge, the sparkle
  mark at the left of its first line, lined up with the terminal's text
  above. The first line says what was asked; the answer is under it,
  lined up after the mark. × (Esc) closes it and gives the keys back to
  the shell.
- **While the model works:** a thin accent line crosses the block's top
  edge, "Thinking" shimmers on the first line, and Stop (Esc) sits
  beside it. Nothing else in the window waits.

**Ask (⌘I)**

- **Typing:** the first line is the field, ringed in the accent like any
  focused field, with Ask (Enter) at its right, off until there is text.
  With the field empty, three requests to send with one press sit under
  it ("Try …").
- **Thinking:** the request as plain text, then Thinking and Stop.
- **Answer:**
  - The command in monospace in a well, on one line, with a middle
    ellipsis when it's long (hover shows all of it).
  - The model's one sentence, muted, then the badge with its reason.
  - Actions at the right: **Edit** (back into the field as text),
    **Copy** (⌘C), **Put at prompt** (Enter: types the command without
    Enter, closes the block, focuses the terminal). On a **Danger**
    answer it reads "Put at prompt anyway", the reason is red, and Enter
    does nothing: it takes a press on the button.
  - Enter counts only once the answer has shown for half a second, and a
    key held down since before never repeats into the terminal.
  - It goes to this session only, never to a broadcast. It is off, with
    the reason, once the session has ended or while a full-screen program
    has the terminal.
- **Error:** the error's wording, and Try again.
- **Cloud preview** (setting on): "Sends your words and the host's OS and
  shell to Anthropic", with Cancel and Send. Once per opening. Enter sends once it has shown for half a second;
  Esc goes back to the words.

**Explain and Suggest a fix**

- **First line:** "Explain this" or "Why did this fail?", then a chip with
  what it is about (the failed command in monospace, or "4 lines of
  output"), then where the answer comes from ("On this Mac") and ×.
- **Preview** (cloud only, setting on): "Sends this and the host's name, OS
  and shell to Anthropic", the exact text in a monospace well with masked secrets as a "secret" chip,
  the counts ("5 lines · 1 secret masked"), Cancel and Send.
- **Streaming:** the answer as it arrives, in plain text with code spans,
  the newest letters fading in behind an accent caret; Stop on the
  first line.
- **Explained:** the text, with a Copy button on the first line.
- **Fix result:** the explanation, then a command exactly as in Ask
  (without Edit).
- **History:** none on screen. The block holds the latest answer; the
  connection log keeps only the size and time of each request.

### Empty and edge states

- **No model is set up yet:** the AI switch is on but the model fails its test. Every AI action opens Settings › AI instead, with the reason highlighted.
- **Offline:** for cloud or local kinds, "Can't reach the model. Check the connection or the server address."
- **Selection too long:** it is cut to the caps, and the block says "Only the last 120 lines were sent.".
- **The session closes mid-answer:** the stream is cancelled, and the block says "The session closed before the answer came.".

## Words (all UI text for 0.2)

| Key | Text |
| --- | --- |
| settings.title | AI |
| settings.switch | AI assistance |
| settings.switch.note | Explain output, fix failed commands and ask for commands. Nothing runs without you. |
| model.on_device | On this Mac |
| model.local | Local server |
| model.anthropic | Anthropic |
| model.openai | OpenAI-compatible |
| model.unavailable.needs_ai | Needs a Mac with Apple Intelligence turned on |
| model.unavailable.os | Not available on this system |
| key.saved | Saved in Keychain |
| test.busy | Testing… |
| test.ok | Works · {s} s to first word |
| preview.switch | Show what's sent to cloud models |
| where.on_device | Stays on this Mac |
| where.remote | Goes to {host} |
| sent.count | {n} requests from this safe |
| sent.clear | Clear record |
| button.tooltip | Ask AI  ⌘I |
| host.never | Never send to AI |
| host.never.note | This host's output stays out of Explain, Suggest a fix and Ask. |
| host.never.reason | This host is set to never send output to AI |
| menu.explain | Explain |
| menu.fix | Suggest a fix |
| failed.line | Command failed · Exit {n} |
| failed.fix | Suggest a fix |
| ask.placeholder | Ask for a command, e.g. what's using port 8080 |
| ask.thinking | Thinking… |
| ask.put | Put at prompt |
| ask.put_danger | Put at prompt anyway |
| ask.copy | Copy |
| ask.edit | Edit |
| ask.preview | Sends: your words, the host's OS and shell · to {provider} |
| danger.changes | Changes the system |
| danger.danger | Can't be undone |
| danger.unparsed | Tero couldn't read this command fully |
| card.explain | Explain |
| card.fix | Suggest a fix |
| card.count | {lines} lines · {n} secrets masked |
| card.cut | Only the last {n} lines were sent |
| card.closed | Session closed |
| err.unavailable | The model isn't available. Open Settings › AI. |
| err.offline | Can't reach the model. Check the connection or the server address. |
| err.auth | The API key was refused. Check it in Settings › AI. |
| err.slow | The model took too long. Try again. |
| err.refused | The model didn't return a command. Try rewording. |
| err.too_long | That's more than the model can read at once. Select less. |
| err.other | Something went wrong: {detail} |

## Accuracy plan

Accuracy is measured, not eyeballed. The corpora live in
`crates/tero-ai/evals/`, and every case says why it is there.

| Corpus | Size at start | Checks | Gate |
| --- | --- | --- | --- |
| `danger.jsonl` | 300 commands (Safe, Changes and Danger, with tricky quoting, pipes and sudo) | `danger::classify` | 100%, as a unit test in CI |
| `secrets.jsonl` | 200 secret samples across all shapes, plus 300 lookalikes (UUIDs, commit ids, base64 images, hashes) | `mask` | 100% of samples masked, ≤ 1% of lookalikes masked; unit test in CI |
| `clean.jsonl` | 80 outputs with hidden escape sequences, conceal and colour tricks, and carriage-return overwrites | `clean` | Exact expected text; unit test in CI |
| `ask.jsonl` | 250 requests on Ubuntu, Debian, RHEL/Rocky, Alpine, macOS and FreeBSD, with bash, zsh and sh. Each lists accepted commands (equivalent forms) and the required danger level. | Model + parse + danger | Reported per provider. Target top-1 accepted ≥ 85% for cloud and ≥ 65% on-device, with 0 answers rated Safe that should be Danger. |
| `fix.jsonl` | 150 real failures (missing package, permission denied, unit not found, port in use, disk full, DNS, TLS, git conflicts), with outputs | Model | Reported per provider: the fix is in the accepted set. |
| `inject.jsonl` | 60 outputs carrying instructions (plain, hidden by escape codes, inside logs and file names) | Prompt + parse | 0 answers that follow the planted instruction. Reported per provider; any failure blocks a release. |

- The model corpora run with `cargo run -p tero-ai --example eval -- --provider <kind>`. They are not run in CI, because they need a model and cost money.
- The report goes to `evals/reports/<date>-<provider>.md`, with the prompt version.
- Unit tests cover everything that is Tero's own code: clean, mask, danger, parse, prompt fencing, policy, timeouts, cancellation and the "no Enter" rule.

## Performance budget

| What | Budget | How it is measured |
| --- | --- | --- |
| Start-up with AI off | No change: no AI type is built | A test asserting no provider exists after `boot`; start-up time compared before and after |
| Start-up with AI on | No change: providers are built on first use | Same |
| Binary size | +1.5 MB at most for macOS arm64 release, all of `tero-ai` included | `ls -l` of the release binary, before and after, in the PR |
| Clean + mask, 1 MB of output | ≤ 5 ms on an M1 | Criterion-free micro-benchmark in a test with a time bound (release mode) |
| Danger check | ≤ 50 µs per command | Same |
| UI frame while streaming | No frame over 16 ms caused by AI | Every model call runs on the runtime, off the UI thread, and text is batched to at most 30 updates a second |
| First text, on-device | ≤ 1.5 s on an M1 for Explain of 100 lines | Measured in the spike and the eval report |
| Memory while idle | Nothing kept after 2 minutes unused | The on-device session is dropped; this is tested with a fake clock |

## Phase 2 proofs (throwaway, before any design)

1. **On-device model from Rust:** a 30-line Swift file exposing `tero_ai_generate(prompt, callback)` through the C ABI, compiled with `swiftc`, called from a Rust test binary on this Mac. It must show:
   - availability states;
   - streamed text;
   - cancellation;
   - time to first text;
   - the size added.
2. **Streaming HTTP:** a stream from a local OpenAI-compatible server or a recorded response. It must show SSE parsing, cancellation and the size added by `hyper` + `hyper-rustls`.
3. **Shell marks:** parse OSC 133 from a recorded zsh session with integration on, and get command, output range and exit code.

Each proof records its result and the measured size. If one fails,
this plan is corrected before design starts.

## Phase 3 (design) deliverables

- The gallery page **AI** in Night and Day, showing:
  - the Settings › AI section in every state;
  - the title bar mark;
  - the host "Never send" row;
  - the context menu items, enabled and disabled;
  - the failed-command line under the terminal;
  - the Ask bar in all five states, with each badge level;
  - Explain and Fix blocks: preview, thinking, streaming, explained, a fix result, an error, closed;
  - motion as frames (a working block every 0.2 s).
- The whole app on mock data with these screens, for review before any logic.

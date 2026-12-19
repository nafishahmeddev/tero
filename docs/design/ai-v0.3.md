# AI in Tero (0.3): the terminal is the conversation

The plan AI is built to, in the app since 2026-12-19. It replaces how AI looks
and behaves in [ai-v0.2.md](ai-v0.2.md). What stays from there: off by
default, the providers, masking, the danger rules, and that nothing a
model writes runs by itself.

## Why 0.2 feels bolted on

| What happens now | Why it feels like a bridge |
| --- | --- |
| Ask, Explain and Fix open in a panel docked under the terminal. | The answer is never where the work is. It also squeezes the terminal, so the shell redraws each time. |
| Each request starts from nothing. | "Now restart it" can't work: it knows neither the last answer nor what was just run. |
| Ask knows the host's OS and shell, and nothing on the screen. | You have to describe an error that is right in front of you. |
| A command ends at a Put at prompt button. | Asking, reading, pressing, then running are separate steps in separate places. |
| Failed commands are noticed only where the server's shell reports them. Most don't. | On an ordinary server, AI never speaks up. |
| A model that isn't ready is discovered by asking and failing. | The first try looks broken. |

## The model

There is no AI panel. You ask on the prompt line; the answer stays in the
scrollback under what it is about; its commands run in that session with
one press, and their output follows. Scrolling up shows the whole
exchange in order.

1. **Ask where you type.** `#` on an empty prompt, or ⌘I (Ctrl+Shift+I)
   anywhere, turns the prompt line into a question. Return asks,
   Shift+Return makes a new line, Esc gives the prompt back; `#` again
   types a plain `#`. There is no Send button.
2. **It sees what you see.** Chips show what goes with the question: the
   host, the folder, the last command and how it ended, and the answer it
   follows. Each chip except the host can be taken off.
3. **The answer is written properly:** headings, lists, tables, quotes and
   coloured code, drawn as it arrives.
4. **Run means run.** Each command has Run (⌘Return, Ctrl+Return), Edit
   and Copy. Run runs it at once. A command that can do harm asks first,
   in its own place, naming the host. Edit puts it at the prompt instead.
5. **It follows through.** The command then says how it ended, with a way
   to its output. If it failed, Suggest a fix goes on from there.
6. **Keep going.** The next `#` continues from the last answer and from
   what was run since.
7. **It speaks up once, quietly.** A failed command gets one line under
   its output: Suggest a fix. The next command takes it away.
8. **Explain in place.** The explanation opens under the selected lines,
   and the output after them moves down.

## Rules

| # | Rule | Test |
| --- | --- | --- |
| R1 | Nothing runs without a press on that command (or Run all for its answer). | Every path that writes a Return starts at one message; nothing a model sends makes it. |
| R2 | What Tero's rules rate "Can't be undone" asks first: "Run on api-prod-01? This deletes files for good." Run anyway or Cancel. ⌘Return never answers it. | Each danger rule leads to the question; the key does nothing there. |
| R3 | A host can be set to ask before every run. It is on by default for hosts in a group named Production. | Same question for a safe command there. |
| R4 | A command runs in the session its answer is in, even if another pane has the keyboard since. | Two panes; the right one gets the bytes. |
| R5 | Run works only at an empty prompt. With text typed there, a program running or the session closed, Run is off and says why. | Each state. |
| R6 | A command of several lines, or one with unseen characters, is never run: Edit and Copy only. | Parser corpus. |
| R7 | Run all is offered only when every step is rated safe. It waits for each to end, and stops at the first that fails; the rest say Not run. Esc stops it after the step that is running. | Order, stop, Esc. |
| R8 | Without exit codes (the shell doesn't report) there is no Run all, and a command says Ran, never Done. | A session without marks. |
| R9 | `#` asks only where Tero knows the prompt is empty. Elsewhere `#` is a plain `#`, and ⌘I asks. | Editor, heredoc, typed text. |
| R10 | Answers are drawn between lines of the terminal. They never enter the shell's screen, its size doesn't change, and copying output leaves them out. | View tests. |
| R11 | While a full-screen program runs, answers are hidden and ⌘I is off, with the reason. | Alternate screen. |
| R12 | Replaced by T1–T7 of [ai-thread.md](ai-thread.md): a question carries all that happened in the session, masked, and cut only when the model has no room. | Thread and conversation tests. |
| R13 | One answer is open at a time. Earlier ones close to one line and open again with a click. They last as long as the session and are not saved. | Open and close. |
| R14 | A cloud model shows what it will be sent, in the same place, the first time in a session and whenever another kind of text goes with a question. Settings can turn that off. | Preview tests. |
| R15 | When the model can't answer, the line says so before anything is typed, with the way out. | Each state. |
| R16 | For another host, Run goes to that host's open session. If there is none, the button says Connect and run, and waits for its prompt. | Routing. |
| R17 | Links in an answer show their address and can't be pressed. Nothing in an answer but Tero's own buttons does anything. | Renderer has no link message. |
| R18 | Suggestions as you type are a separate switch, off at first, and only for a model on this computer or network. The Right key takes one. Tab stays the shell's. Not in the app: they wait for a local model whose first letters come within 300 ms. | Key routing. |
| R19 | The view follows new text only from the bottom. Scrolled up, what is being read stays where it is, however an answer above or below it grows. | Flow tests. |
| R20 | An answer's text is selected like the terminal's: drag, double-click for a word, triple-click for a paragraph, through lists, tables and code in reading order. Copy takes what is selected, and with nothing selected the open answer. | Pointer tests. |

## Noticing a failure

In this order; the first that applies decides.

1. **The shell reports it.** Tero starts bash, zsh and fish so they report
   each command, its folder and its exit code, for that session only.
   Nothing is written on the server. Settings › AI has the switch ("Shells
   report their commands"), on once AI is on, and each host can turn
   it off. Exit codes 130 and 148 (stopped by you) are not failures.
2. **Its output shows it.** Where the shell can't report: after Return,
   once output stops and the prompt's own text is back, the last lines are
   read for an error a shell or a common tool words the same way every
   time: "command not found", "Permission denied", "No such file or
   directory", "could not resolve host", "Connection refused", a stack
   trace's first line. The hint then names it instead of an exit code.
   Only lines after the command count, never those of `cat`, `less`,
   `grep`, `tail` or `journalctl`, which show other programs' errors.
3. **Neither.** Nothing is said. A missed hint costs little; a wrong one
   teaches you to ignore it.

## Proved before building (phase 2)

1. **Lines between lines.** Works: blocks stand between rows, the shell's
   size never changes, and scrolling, selecting and finding stay right
   (`tero-term`: `flow.rs`, `blocks.rs`, tested).
2. **Shells that don't report.** Works over SSH with bash 3.2 and with
   zsh; nothing is written on the server (`tero-core`: `start.rs`,
   `shell/`, `tests/shell_start.rs`). bash 3.2 can't report a bare
   `( … )` subshell. A shell Tero starts itself doesn't print the server's
   "Last login" line. Not tried: bash 4.4 and later, fish, and a server
   other than the test one.
3. **Suggestions as you type.** Not measured: the system's model wasn't
   ready on the test Mac. Left out until it is (R18).

## Parts (`tero_ui::components::inline`)

| Part | What it is |
| --- | --- |
| `terminal_lines`, `terminal_flow` | Lines of a terminal, and a terminal with blocks between its lines. |
| `band` | What every inline piece sits on: edge to edge, `band`, a hairline above and below. Its mark starts at the terminal's own left edge. |
| `InlineAsk` | The question line: prompt, mark, field, keys, then the chips. |
| `InlineAnswer` | The question, what came back, and what to do next. |
| `InlineCommand` | A suggested command and where it stands: ready, asking, running, done, failed, not run. |
| `markdown`, `markdown_partial` | An answer's text, whole or arriving. Half-typed marks and tables wait, so nothing changes shape. |
| `inline_past` | An earlier answer on one line. |
| `fix_hint` | The line under a failed command. |
| `ask_hint` | Shown once, at the first free prompt: how to ask. |
| `prompt_hint` | The key that takes a suggestion at the prompt (drawn only, see R18). |

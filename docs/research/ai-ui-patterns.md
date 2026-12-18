# AI in the interface: the established patterns, and Tero's choice

The common ways that tools built around a model show it. Only the
principles are described here: no assets, layouts or wording are taken
from any product. Each Tero feature is then mapped to the pattern it
uses, with the reason. The plan itself is in
[../design/ai-v0.2.md](../design/ai-v0.2.md).

## The patterns

| Pattern | What it is | Where it works |
| --- | --- | --- |
| **Inline prompt bar** | A one-line field opened by a shortcut, docked where the work is. You type a request, and the result lands back in the work. | Turning a short request into one action. It is keyboard-first and closes when done. |
| **Side-panel assistant** | A panel beside the work that streams longer answers as formatted text. | Reading and explaining. It stays open while you keep working. |
| **Result block with actions** | A command or code shown in monospace, with its actions (insert, copy, edit) right on it. | Every answer that is something to run. |
| **Ghost text** | A grey suggestion after the cursor, taken with a key. | Completing what is being typed. |
| **Suggestion chips** | Small buttons offering a likely next step, shown where it matters. | A state the tool noticed, such as a failure. |
| **Context chips and preview** | What will be sent, shown before sending, with sensitive parts marked. | Anything sent off the device. |
| **Streaming and stop** | Text appears as it arrives, with a busy mark and a Stop button. | Any answer longer than a moment. |
| **Model picker** | A choice of which model runs, with where it runs. | Settings, not every request. |
| **Error and retry** | One plain sentence on what went wrong, with Try again. | Every request. |

Signs of a generic look that well-made tools avoid: magic or sparkle
icons, a special colour for "AI", gradients or glows on AI surfaces,
chatty filler ("Sure! Here's…"), and a chat thread for things that are
one action.

## Tero's choices

| Tero feature | Pattern | Why this one |
| --- | --- | --- |
| **Ask** (⌘I) | Inline prompt bar, docked at the bottom of the pane like Find, with a result block | A request is one line, and its answer is one command for this shell, so it should stay where the command will go. A chat thread would add steps and history that nobody reads. |
| **The command answer** | Result block with actions: the command in monospace, one sentence, the danger badge, then Put at prompt, Copy and Edit | The person decides. Put at prompt types the command without Enter, so nothing runs by itself. The badge comes from Tero's rules, beside the action it warns about. |
| **Explain** | Side-panel card, streaming | An explanation is a few sentences to read while the output stays in view. The panel already holds Host, Snippets and Look. |
| **Suggest a fix** | A suggestion chip on the pane head when a command fails, then a side-panel card that ends in the same result block as Ask | A failure is the moment the tool notices. The chip offers help only then and gets out of the way after. The fix is an explanation plus a command, so it uses both. |
| **What is sent** | Context preview: the exact text in monospace, secrets shown as a "secret" chip, and a count line | The person sees exactly what leaves the computer, and which secrets were taken out, before anything goes. It is shown for cloud models, and is on by default. |
| **While answering** | Streaming text, a spinner with "Thinking…", and Stop | Nothing in the window waits on the model. |
| **Settings › AI** | Model picker as a `select`, with where the text goes stated in words | Where text goes is the question that matters, so it is a line of its own: "Stays on this Mac", or "Goes to …". |
| **AI is on** | A small mark in the title bar showing where text goes: `cpu` for this Mac, `server` for a local server, `cloud` for a service | Says what is true (where the text goes) rather than decorating. No sparkles. |
| **A host that never sends** | Its AI controls are shown disabled, with the reason as a tooltip | Designing the state, not the error: the control cannot be pressed into a failure. |
| **Errors** | One fixed sentence and Try again, in the bar or card where the request was made | Every error says what to do next. |

Not used, and why:

- **Ghost text in the terminal.** The shell owns the line being typed.
  Drawing over it would fight the shell's own completion and make it
  unclear what is actually typed.
- **A chat thread.** Every task here is a single action. Explain and Fix
  cards stay as a short list in the panel for this session only.

## Visual rules for every AI surface

- **Same parts as the rest of Tero:** the same surfaces, radii, type scale
  and Lucide icons. Sapphire stays the only accent. Amber and red are used
  only for the danger badge, as on every other status.
- **Icons name actions:** `book-open` for Explain, `square-terminal` for a
  suggested command, `square` for Stop, `copy`, `pencil` for Edit, `send`,
  and `eye` for the preview. No sparkles.
- **Words:**
  - Plain and specific, with no greeting or filler.
  - The model's text is shown as it came, under a plain label.

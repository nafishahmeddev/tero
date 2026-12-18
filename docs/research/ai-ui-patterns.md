# AI in a terminal: what polished tools do, and Tero's choice

Principles only, from looking at how terminals and editors with
built-in models present them. No assets, layouts, values or wording are
taken from any product. The plan is in
[../design/ai-v0.2.md](../design/ai-v0.2.md); the parts are in
design-system.md, "AI layer".

## History

- **Round 1 (2026-12-18):** flat cards in the side panel. Rejected as not
  looking like an AI tool.
- **Round 2:** a glowing gradient ring, chat bubbles, a gradient avatar.
  Rejected as ugly.
- **Round 3:** this note. The tools that feel polished turned out to use
  almost none of round 2's effects.

## What the polished tools have in common

| Observation | What it means for Tero |
| --- | --- |
| **AI output lives in the terminal's flow,** as blocks the same width as the terminal, not in a side chat. | Answers dock under the terminal, full width, next to the prompt they are about. |
| **No chat bubbles for the answer.** The person's request is one line; the answer is plain text under it, set off by position and a small mark in the gutter. | The first line of the block is the request; the answer is under it, lined up after the mark. |
| **No glow and no gradient.** Mode is shown by a hairline in the accent, or a small mark. Status uses the same red or green bars as ordinary output. | The block has a hairline edge, accent only while it has the keyboard. |
| **One small mark,** at the size of the text around it, in a fixed column. | The sparkle at icon size, in the accent, at the start of the block. |
| **Commands sit in a dark well,** in the terminal font, with a few actions and their keys. Running always needs a person's yes. | The command well, Copy, and Put at prompt (typed, never run). |
| **Waiting is quiet:** a muted line ("Thinking…", or a thin moving line), never a spinner overlay. | A 2 px line crossing the block's top edge, and "Thinking" with a band of light. |
| **Context is a chip:** what is attached (a command, some lines) is a small token next to the request. | "sudo systemctl restart ngnix" or "4 lines of output" in a quiet chip. |
| **Controls appear when relevant.** The default input is a clean terminal; AI controls show once AI is in use. | The block appears only when asked for. The empty Ask shows three suggestions. |
| **Density.** Text at body size, tight line spacing, small gaps, actions aligned to one edge. | The same type scale and 4 px spacing as the rest of Tero. |

What made round 2 look cheap, point by point:

1. **The glow** blurred into the terminal and other blocks, muddy in Day.
2. **Gradient ring and avatar** added a second colour with no meaning.
3. **Bubbles** squeezed answers into a narrow panel. Commands wrapped,
   and the text was far from the prompt it was about.
4. **Three kinds of motion** at once (ring, glow, dots) where one says
   "working".
5. **Uneven density:** a 24 px avatar beside 13 px text, and big empty
   pills for suggestions.
6. **Placeholder-looking requests:** sent text in the muted field colour.

## Not used

- **Ghost text in the terminal.** The shell owns the line being typed.
- **A long chat history on screen.** Each request is one action.

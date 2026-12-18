# AI in the interface: the established patterns, and Tero's choice

How tools built around a model usually show it, with the principles
only. No assets, layouts or wording are taken from any product. Each Tero
feature is then mapped to a pattern. The plan is in
[../design/ai-v0.2.md](../design/ai-v0.2.md), and the parts are in
design-system.md under "AI layer".

Round 1 (2026-12-18) kept AI surfaces flat. Nafish rejected it: it lacked
the light and bubbles people know from AI tools. Round 2 adds an AI
layer, scoped to AI surfaces only.

## What AI surfaces commonly look like

| Pattern | How it is drawn | Why it works |
| --- | --- | --- |
| **Lit prompt bar** | A rounded bar with a gradient ring, often turning slowly. A soft glow lights while the assistant thinks or replies, then fades. | It says "the assistant is here and working" without words, and it ties the waiting to the place the answer will land. |
| **Glow as a signal** | Light on the edge of a container, kept narrow so content keeps its contrast. | Design systems that use it warn that a glow can read as focus or as an active field. So it is kept to AI surfaces, and only while working. |
| **AI colour** | One or two hues set aside for AI (often blue into violet), on rings, marks and icons, but not on buttons. | People learn to see "this is AI" at a glance. Keeping it off buttons stops it competing with the accent. |
| **Assistant mark** | A small round avatar, usually a sparkle on a gradient, beside each answer. | It names who is speaking, the way an avatar does in a chat. |
| **Bubbles** | The person's words at the right on a tint; the answer at the left, beside the mark; the corner nearest the speaker tucked in. | Who said what is clear without labels. |
| **Thinking state** | Pulsing dots, a shimmer passing over a word, or both. | It shows that work is happening before any text exists. |
| **Streaming reveal** | Words appear as they come, the newest fading in, with a caret, and a Stop button. | Answers feel immediate, and can be stopped. |
| **Suggestion chips** | Pills with ready-made requests in an empty state or under the field. | They show what can be asked, with one press. |
| **Result block with actions** | Code or a command in monospace, with Copy and Insert on it. | The answer is something to use, not only to read. |
| **What is sent** | The text that will leave the device, shown before sending, with sensitive parts marked. | It builds trust when a cloud model is used. |
| **Reduced motion** | Non-essential movement is removed, not only slowed. | It is needed for accessibility. The light can stay; the movement goes. |

## Tero's choices

| Tero feature | Pattern | How |
| --- | --- | --- |
| **Ask** (⌘I) | Lit prompt bar | Docked under the terminal, with the mark at the left and suggestion chips under an empty field. The ring lights while typing and thinking, and the glow breathes while it waits. The answer opens above the field. |
| **The command answer** | Result block with actions | The command in the terminal font, one sentence, the risk badge from Tero's rules, then Edit, Copy and Put at prompt (typed, never run). In a narrow bubble the command wraps, so nothing is hidden. |
| **Explain, Suggest a fix** | Bubbles on the side panel's AI page | The request and the text it was about at the right. The answer at the left beside the mark, which is lit while it streams. |
| **Thinking** | Dots and shimmer | Three dots in the AI colours rising in turn, and light passing over "Thinking". |
| **Streaming** | Reveal with a caret, and Stop | The newest letters fade in over 0.18 s. |
| **Empty AI page** | Starters | The large mark, one line on what can be asked, and three chips. |
| **What is sent** | Preview card | Shown before anything goes to a cloud model. It is Tero's own card, not a bubble, because nothing has been sent yet. |
| **AI is on** | The sparkle in the title bar | It opens the AI page and stays lit while that page is open. The tooltip says where text goes. |
| **Settings › AI** | Model picker | The mark leads the switch. Where text goes is a plain line. |

## Two directions to choose from

- **Aurora:** a Sapphire-to-Iris ring that turns once every 6 s. It has
  two glows, Sapphire close and Iris wide, and a gradient mark. It is the
  most recognisably "AI", and the boldest.
- **Halo:** a solid Sapphire ring with a close glow, and the mark on the
  accent tint. It is calmer, and nearer the rest of Tero.

**Recommendation: Aurora.** It is what was asked for (visible light and
life). The light only shows while AI is working, so it never sits on
screen at rest. Its second hue sits next to Sapphire, so it reads as one
light, not a new brand colour.

## Not used

- **Ghost text in the terminal.** The shell owns the line being typed.
- **Gradient text.** It is common for an assistant's name, but it costs
  contrast. Tero keeps text solid and puts the gradient on the mark.
- **A long chat history.** Each request is one action. The AI page keeps
  this session's exchanges only.

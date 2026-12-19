# AI as one conversation with the session

Built 2026-12-19, but for T15–T17, which are planned. It changes what AI remembers, what it does
after a command ends, and how it is drawn. From
[ai-v0.3.md](ai-v0.3.md) stay: asking with `#` or ⌘I, the danger rules,
masking, R4–R6, R9–R11, R15–R20. Research:
[../research/ai-agent-loop.md](../research/ai-agent-loop.md).

## The idea

The session is the conversation. A question is a line at the prompt like
any other; what the model says stands under it as output does; the
command it suggests waits on the next prompt line, and becomes the real
command when you run it. A thin line down the terminal's left edge joins
everything that belongs to one problem, the real commands and their
output included.

## What is remembered

One ordered record for each session:

| Entry | Holds |
| --- | --- |
| Question | Your words, and the lines you had selected |
| Answer | Its text and the commands it gave |
| Command | The line, the folder, how it ended, its output, and whether you or an answer gave it |

| # | Rule | Test |
| --- | --- | --- |
| T1 | Every request sends the whole record in the order it happened, with everything run since the last one. Ask, Suggest a fix, Explain and the next step all send the same record. The first question takes in the last six commands, which is what the terminal remembers. | Order; each kind |
| T2 | Always sent, never cut: the host, system, shell and folder, the question the conversation began with, and the newest question. | Smallest room |
| T3 | Text is masked when it enters the record. Nothing unmasked is kept. | A password in output |
| T4 | Long output keeps its first 20 and last 60 lines, and up to 20 lines between that name an error. "‹140 lines left out›" stands where the rest was. Of output over 64 KB the terminal keeps the end, and the record says so. Secrets are masked before anything is cut. | Lengths; an error in the middle |
| T5 | When the record is more than the model can take: first the output of the oldest commands goes (the command and how it ended stay), then the text of the oldest answers (the question and its commands stay), then the oldest entries. The newest three outputs go last. | Each step, in order |
| T6 | Nothing is cut in silence: the context line says what AI can still see. | Same numbers as sent |
| T7 | No model is asked to summarise. | No such request exists |
| T8 | A new conversation starts with "New conversation", in the context line and in the session's menu. The old one stays in the scrollback, closed. | Nothing old is sent |
| T9 | The record is kept in the safe with its host, sealed like a password, the newest conversation only and at most 64 KB. Settings › AI has "Remember conversations", on. Off, Never send to AI on the host, or a new conversation deletes what was kept. | Sealed; capped; off deletes |
| T10 | On connecting to a host with a conversation from the last 7 days, one line at the first prompt offers it once: what it was about and when, Continue or not. Nothing is sent until you continue. | Age; nothing sent |

## The loop

| # | Rule | Test |
| --- | --- | --- |
| T11 | The model is asked for one step at a time. | Prompt |
| T12 | When a command an answer gave has ended, its output goes back by itself and the model says what it shows and what to do next. | Demo server, test model |
| T13 | The loop rests when an answer has no command, when you type at the prompt, press Esc or close the answer, or when the command was stopped with Ctrl+C. | Each |
| T14 | A command you type yourself is added to the record but sends nothing by itself. | No request |
| T15 | "Let AI look around" is a switch on a host, off at first: commands Tero itself rates as only reading then run without a press. It is never offered where the host asks before every command. | Off; on; a host that asks |
| T16 | What runs unasked comes from a list of its own, stricter than the Safe rating: every part of a pipeline on it, no redirection, substitution or sudo, no wildcard program names, and no reading of keys, shadow files, `.env`, shell history or credential folders. | Corpus of ways around it |
| T17 | After 8 such commands in a row it stops and asks whether to go on. | Count |
| T18 | A cloud model still shows what it sends the first time (R14). Looking around on a cloud model needs that agreement first. | Order |

## How it looks

| Part | What it is |
| --- | --- |
| The line | 2 px at the left edge, in the accent at low strength, from the question to the newest turn. It runs past the real commands and their output. Every turn has its mark on it: the sparkle for an answer, a check or a cross for a command that ended. |
| A question | The prompt line itself, in the terminal's font, the sparkle where `$` was. |
| An answer | On the terminal's own background, no band and no card, starting where the terminal's text starts. |
| The next step | The command on the prompt line, waiting: in its colours but quiet, with Run ⌘Return, Edit and Dismiss at the end of the line, and what it does under it. Running it makes it the real line, so no copy of it is left above. Typing something else puts it quietly under its answer, where it can still be run. A dangerous one asks on that same line. |
| While it works | Its words arrive at the line's end, or the light passes over "Thinking" or "Reading the output". Nothing else moves. |
| Context line | Under the question while you type: what AI can see ("5 commands, 3 answers") and a small meter of how full it is. A press lists every entry with its size; each can be taken out. New conversation is there too. |
| Folded | A press on the line, or on the first question, folds the conversation to one line: the question, steps, how it came out. |
| Moving | ⌥↑ and ⌥↓ go from turn to turn while the shell has no use for them: an answer waits at the prompt, or you have scrolled up. |

# AI: gaps found, and their fixes (2026-12-19)

Every step of using AI in Tero 0.2, checked against how AI works in
terminals and editors built around it (principles only). **Built**:
in the app and tested, to the rules in
[../design/ai-v0.3.md](../design/ai-v0.3.md).

| # | Where | Gap | Severity | Fix | State |
| --- | --- | --- | --- | --- | --- |
| 1 | Place | Answers open in a panel under the terminal, away from the work, and resize the shell | High | Answers between the terminal's lines | Built |
| 2 | Run | A command is typed but not run; you press Return yourself | High | Run runs it in that session; Edit and Copy beside it | Built |
| 3 | Run | Nothing says how the command ended | High | Done, or the exit code, on the command, with a way to its output | Built |
| 4 | Run | Only one command per answer | High | Numbered steps; Run all for safe ones, stopping at a failure | Built |
| 5 | Run | A dangerous command differs only by its badge | High | Asks in place, naming the host; the Run key can't answer | Built |
| 6 | Follow-up | Every request starts from nothing | High | Carries the last answers and the output since | Built |
| 7 | Asking | Ask can't see the screen | High | Host, folder, last command as chips you can take off | Built |
| 8 | Failures | Noticed only where the server's shell reports them | High | Tero has the shell report; known error texts where it can't | Built |
| 9 | Answers | Only paragraphs and inline code; a table or list shows its marks | High | Full Markdown, steady while it arrives | Built |
| 10 | Answers | Ask and Fix refuse anything but two or three exact lines, so a good answer can fail | High | Answers are text; commands are read out of them | Built |
| 11 | Setup | A model that isn't ready is found out by failing | High | Said before you type, with Choose another model | Built |
| 12 | Setup | Turning AI on leaves you in Settings with no first step | Medium | Once ready, the prompt shows one hint, once: `#` to ask | Built |
| 13 | Setup | The key is saved without a check | Medium | Save tests it and says Key refused at once | Built |
| 14 | Asking | Send buttons break the flow | Medium | Return sends; the keys are shown, and can be pressed | Built |
| 15 | Asking | One line only | Medium | Shift+Return | Built |
| 16 | Asking | Earlier questions can't be recalled | Medium | Up and Down in an empty question, for the session | Built |
| 17 | Waiting | "Thinking" says nothing | Medium | Says what it is doing: reading the last command, then answering | Built |
| 18 | Waiting | The block changes height as the answer lands | Medium | The first line is as tall in every state | Built |
| 19 | Long answers | No rule for scrolling | Medium | Follows new text only if you are at the bottom; your place is kept otherwise | Built |
| 20 | Long answers | Lines run the window's width | Medium | One column of about 90 letters | Built |
| 21 | Copy | Text in an answer can't be selected | Medium | Selected like terminal text; Copy on the answer and on each code block | Built |
| 22 | History | An answer is gone when closed | Medium | Closes to one line in its place, and opens again | Built |
| 23 | Errors | Offline, over the limit and a refused key only offer Try again | Medium | Each has its way out: another model, Settings; the question is kept | Built |
| 24 | Privacy | The preview shows every time, or never | Medium | First time in a session, and when what goes changes | Built |
| 25 | Hosts | "Never send" hides AI without a word | Medium | ⌘I says so, with Edit host | Built |
| 26 | Hosts | No extra care on production | Medium | Ask before every run, per host; on for a Production group | Built |
| 27 | Other hosts | "The same on api-2" can't work | Medium | The command names its host and runs there | Built |
| 28 | Explain | Only in the right-click menu | Medium | ⌘I with lines selected asks about them | Built |
| 29 | Keyboard | No key for the suggested command | Medium | ⌘Return runs, Esc closes, Tab moves between commands | Built |
| 30 | Accessibility | State shown by colour alone | Medium | Always a word or an icon with it: Done, Exit 1, Not run | Built |
| 31 | Reduce Motion | The fade of new letters | Low | No fade, no moving line; text appears as it comes | Built |
| 32 | Speed | The connection starts when you ask | Low | Opened when the question line opens | Built |
| 33 | Light theme | The answer's surface is nearly the terminal's white | Low | Its own colour, `band` | Built |
| 34 | Small window | Chips and keys crowd each other | Low | The keys go under the chips | Built |

## Not taken

- **Running steps by itself.** An agent that decides and runs is another
  product decision; each run here starts with a press.
- **Guessing that plain words typed at the prompt are a question.** A
  wrong guess takes a command away from the shell.

## How others notice a command's end

Shells can mark a prompt, a command's start and its exit code with escape
sequences. Some report by themselves; bash and zsh need a few lines of
setup, which a terminal adds when it starts a shell on the same computer.
Over plain SSH that usually doesn't reach the other side, so most leave it
out, or write to the server's startup files. Tero opens the remote shell
itself, so it can hand those lines over as the shell starts, with nothing
written. Tried on this Mac with bash; a real server, zsh and fish are
still to be tried.

# A debugging conversation that keeps its context (2026-12-19)

How tools that debug with a model in a terminal keep one conversation
going. Principles only. What Tero does with them is in
[../design/ai-thread.md](../design/ai-thread.md).

## Why Tero loses context today

Found in the code, not guessed:

| Cause | What it does |
| --- | --- |
| A command's output goes with the next question only, then never again | Two questions later the model has forgotten the error it was shown |
| Questions and answers are sent first, commands after them | The model can't tell what was run because of what |
| Suggest a fix sends the failed command alone | It starts from nothing, in the middle of a conversation |
| Nothing is sent back when a suggested command ends | You have to ask "and now?" every time |
| Three exchanges are carried, then they fall off without a word | Nobody sees it happen |
| It all lives in the window | Reconnecting or restarting ends it |

## What works elsewhere

1. **One ordered record.** Questions, answers, commands, exit codes and
   output are kept in the order they happened, and each request sends
   that record. Commands you type yourself are in it too: in a terminal
   they are half the story.
2. **Run, read, next step.** The model proposes one step; it runs; its
   output goes back without being asked; the model reads it and proposes
   the next, or says what was wrong. The loop ends when an answer has no
   command in it. One step at a time does better than a list of five
   guesses, since each output changes the next.
3. **Old output is dropped before old words.** Output is most of what
   fills the window and ages fastest. A study that compared the two on a
   standard set of software repairs found that hiding old output solves
   as many problems as having a model summarise it, at about half the
   cost of keeping everything
   ([arXiv 2508.21433](https://arxiv.org/abs/2508.21433)). A model
   provider's own API works the same way: past a limit it clears old
   tool results and keeps the newest three by default
   ([context editing](https://platform.claude.com/docs/build-with-claude/context-editing)).
   A summary costs a request, takes seconds and can be wrong.
4. **Long output keeps both ends and its errors.** The head says what
   ran, the tail says how it ended, and lines that name an error are kept
   from the middle. What was cut is said in place.
5. **Some facts never fall off:** the host, its system and shell, the
   folder, and what you set out to solve.
6. **The window is shown.** How full it is, and what is in it, before it
   matters. Cutting in silence is what makes a model seem forgetful.
7. **Approval is per command, by what it does.** Lists of forbidden
   commands are easy to get around
   ([arXiv 2606.15549](https://arxiv.org/html/2606.15549)). What may run
   unasked has to be a list of what is allowed, checked for each part of
   a pipeline, refusing redirection and substitution. Reading is not
   harmless by itself: a key file can be read.
8. **The conversation stays with the terminal.** Where questions and
   commands share one scrollback, people refer to "that error" and are
   understood. Where they sit apart, the link has to be explained again.

Not found: how any tool treats a command that is still running, or a
measured best share between head and tail. Tero decides those itself.

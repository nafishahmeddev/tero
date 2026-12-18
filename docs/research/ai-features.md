# AI features: research and proposal

Asked on 2026-12-18 what Tero should do now that AI is part of most
terminal work. This page covers what the field does, what can go wrong,
and what fits Tero: a small, native, private SSH client. Sources are at
the end. No other product's screens were studied; only the ideas and the
public research are used.

## What the field does

Across SSH clients and terminals that added AI in 2025–2026 (surveyed
from public feature descriptions; product names are kept out of this
repository), the same features keep appearing:

| Feature | What the user does |
| --- | --- |
| Words to command | Describes a task ("find what fills /var") and gets a command to review. |
| Explain | Selects a command or output and asks what it means. |
| Fix the error | A failed command gets a suggested fix from its output. |
| Inline suggestions | Completions while typing, each with a one-line description. |
| Agent | A model plans several steps and runs commands, with or without approval. |
| Bring your own model | An API key for a cloud model, or a local model through a compatible endpoint. |
| Secret redaction | Keys and tokens are masked before text is sent to a model. |

The common design rule is **the model proposes, a person approves**.
Several clients offer three policies (suggest only, confirm each, run
automatically) with "confirm each" as the default.

## What people trust

A 2026 survey of more than 1,000 system administrators found:

- They trust AI with analysis and prioritisation.
- They draw a firm line at actions that change production systems.
- About half would not let AI act on production without supervision.
- Most want AI to recommend, with a person approving anything with impact.
- Their main fears are wrong actions and access to sensitive systems and data.

An earlier survey (late 2025) reports 75% worried about unsupervised AI
control.

## What goes wrong

- **Prompt injection through terminal output.**
  - Text on a server (a log line, a file, a crafted message of the day) can carry instructions the model follows.
  - One measurement found agentic editors with auto-run executing attacker-planted commands in 74–89% of cases.
  - Instructions can hide in ANSI escape sequences that a person never sees but a model reads.
  - A 2026 benchmark targets terminal output as an injection channel.
- **Approval that doesn't control the action.**
  - Researchers achieved code execution in agent platforms by getting around human approval with argument injection.
  - An approval screen must be the gate itself, not a record kept beside it.
- **Secrets leaving the machine.**
  - Terminal output often holds tokens, keys and environment variables.
  - Pattern-based redaction helps but only knows known shapes, and it has to run before sending, not after.
- **Agents with standing access** (the "lethal trifecta"): private data, untrusted input and a way out in one place.
  - Remote-shell tool servers for agents have had command-injection and remote-execution flaws.
  - Security agencies have warned that adoption is ahead of the protocol's security model.

## What fits Tero

Tero's promise is a small, fast app that keeps your servers private. AI
in Tero should keep that promise, which gives these rules:

1. **Off until switched on.** No model and no network calls by default.
2. **Your model.** A local model, on-device or through a local server, or a cloud key kept in the system keychain. No Tero-run AI service.
3. **Nothing runs by itself.** Every command a model proposes is put at the prompt or shown on a card. The person presses Enter. The terminal is the only place commands run, so what you see is what ran.
4. **You see what leaves.** Before anything is sent, Tero shows exactly what will be sent, with secrets already masked. It also says where the text is going (for example, a local model or a named cloud provider).
5. **Clean input.** Output given to a model is stripped of escape sequences and control codes first, and is marked as untrusted data.
6. **Production is protected.** A host can be marked "never send" or "no AI". A danger check (for commands such as `rm -rf`, `dd` or `mkfs`) is done by Tero's own rules, not by the model.

## Proposed features, ranked

### First: the foundation, plus two everyday helpers

| # | Feature | Why first |
| --- | --- | --- |
| 1 | **AI settings:** a provider (on-device, a local server, or a cloud key), per-host "no AI", and an "AI is on" mark in the title bar. | Every other feature needs it. It makes the privacy promise visible. |
| 2 | **Secret masking and output cleaning:** patterns plus an entropy check, escape sequences stripped, and a send preview. | Without it, the rest is unsafe. |
| 3 | **Explain:** select a command or output and choose Explain. The answer appears in a side card. | It is read-only and can do no harm, and it is the most-asked help. |
| 4 | **Fix:** a failed command offers "Suggest a fix", and the fix is put at the prompt, not run. | It saves the most time day to day. |
| 5 | **Ask for a command:** a command bar ("show what fills the disk"). It knows the host's OS and shell, and puts the command at the prompt with a danger badge from Tero's own rules. | It is the main reason people want AI in a terminal. |

### Next

| # | Feature | Note |
| --- | --- | --- |
| 6 | **Session history, searchable:** commands per host kept inside the safe (encrypted). Ask "what did I change on db-1 last week?" | This also moves the connection log into the safe (backlog item). |
| 7 | **Snippets from history:** pick commands you ran and save them as a snippet with parameters. | It makes snippets useful without typing them. |
| 8 | **Step-by-step agent:** a plan of commands. Each step is shown, approved and run in the real terminal, one at a time. It stops on an error, keeps an audit log in the safe, and never runs on "no AI" hosts. | It is useful for multi-step jobs, but only once 1–5 are solid. |

### Later, and only with care

| # | Feature | Risk to handle |
| --- | --- | --- |
| 9 | **Let outside agents use Tero:** an AI tool on your computer could ask Tero to run a command on a host. You allow each host, and you approve each command in Tero's window, where the command is visible. | This is the riskiest area in the research. It needs per-host grants, approval in Tero's own window, and no standing keys handed out. |
| 10 | **Health hints:** a quiet note when output shows a full disk, a failed service or an expiring certificate. | Prone to noise, and needs care to stay useful. |

### Not doing

- **Automatic running** of model commands, on any host.
- **Sending all scrollback** by default. Only what the person selects, or one failed command's output, is sent.
- **A hosted AI service** run by Tero: it would add cost, an account and a place where your servers' data collects.

## On-device model

On recent Macs, Apple's on-device model can be called from an app, and
it works offline. It is described as a device-scale model, good for
summarising, extraction and classification. That fits Explain and Fix
well, but it is weaker at writing long commands. Tero could use it by
default on Macs that have it, and offer a local server or a cloud key
for more. Linux and Windows would use a local server or a cloud key.

## How it would be built

This follows the project's phases: plan, architecture, design, logic,
audit.

1. **Plan:** every screen, word and rule of features 1–5, including the masking patterns and the danger rules, each with tests.
2. **Architecture:** a `tero-core` module for providers, masking, cleaning and the danger check, with no UI. Prove two things with throwaway tests:
   - calling the on-device model from Rust, which needs a small Swift bridge;
   - streaming answers from a local server.
3. **Design:** the command bar, the explain and fix cards, the send preview, the AI settings and the "no AI" host switch. All of these go in the gallery first.
4. **Logic and tests:** masking, cleaning, danger rules and the approval gate, each with unit tests. Include injection tests using hostile output.

## Sources

- Sysadmin survey 2026: <https://www.action1.com/2026-ai-impact-on-sysadmins-survey-report/>, <https://www.helpnetsecurity.com/2026/07/31/action1-sysadmins-ai-expectations-report/>, <https://www.kiteworks.com/cybersecurity-risk-management/sysadmins-ai-trust-production-systems/>
- State of system administration 2026: <https://www.pdq.com/blog/state-of-system-administration-2026/>
- Prompt injection in agentic editors ("Your AI, My Shell"): <https://arxiv.org/abs/2509.22040>
- Prompt injection to code execution in agents: <https://blog.trailofbits.com/2025/10/22/prompt-injection-to-rce-in-ai-agents/>
- Hidden instructions in escape sequences: <https://www.countercraftsec.com/blog/promptware-prompt-injection-ai-agents/>
- Promptware as command and control: <https://labs.cloudsecurityalliance.org/wp-content/uploads/2026/04/CSA_research_note_promptware_c2_agent_exploitation_20260406-csa-styled.pdf>
- Injection benchmark including terminal output: <https://arxiv.org/pdf/2610.20776>
- Tool-protocol security: <https://arxiv.org/pdf/2512.08290>, <https://stytch.com/blog/mcp-security/>
- Approval that really gates the action: <https://arxiv.org/pdf/2611.19237>
- Secret masking and its limits: <https://dev.to/svn_arv/i-leaked-my-gh-token-to-claude-39dh>
- Apple on-device model: <https://developer.apple.com/documentation/foundationmodels>, <https://developer.apple.com/videos/play/wwdc2025/286/>

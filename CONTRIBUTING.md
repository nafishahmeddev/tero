# Contributing to Tero

Thanks for helping. This page covers how the project is organised, the
rules a change must follow, and how to send it.

## Before you start

- For a bug, open an issue with the steps to reproduce it.
- For a feature, open an issue first so we can agree on the design.
  Tero's look is decided carefully, and a UI change that skips that step
  is hard to accept.
- Security issues go privately: see [SECURITY.md](SECURITY.md).

## Set up

```sh
git clone https://github.com/nafishahmeddev/tero.git
cd tero
cargo run -p tero            # the app
cargo run -p tero-gallery    # the design system gallery
```

Linux needs `pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev`.

To run the app with demo data instead of your own:

```sh
scripts/demo-profile.sh /tmp/tero-demo
TERO_HOME=/tmp/tero-demo cargo run -p tero
```

The layout of the code is described in [docs/architecture.md](docs/architecture.md).

## Rules for a change

### Keep it green

Every pull request must pass these three commands, and CI runs them on
macOS, Linux and Windows:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Design system first

1. A new UI part goes into `crates/tero-ui` first and gets a demo in the
   gallery (`crates/tero-gallery`).
2. Only then does the app use it.
3. Screens use `tero_ui::components` and style classes only.
4. Every size, gap, padding and colour comes from `tero_ui::tokens` or
   the theme. There are no literal numbers or colours in screens; the
   test in `crates/tero-app/src/design_lint.rs` checks this.
5. Check visual changes in both Night and Day. Attach screenshots of
   both to the pull request.

The reasoning for each value is in [docs/design-system.md](docs/design-system.md).

### Tero's own look

Tero has its own design. Don't copy, measure or sample colours from
another product, and don't name other products in code, comments, tests
or docs. Third-party material (fonts, icons, schemes) must have a
licence compatible with GPL-3.0, and it is listed in
[CREDITS.md](CREDITS.md) with its licence text beside the files.

### Code

- Every rule in the logic has a unit test.
- No `unwrap()` outside tests. A poisoned lock uses
  `unwrap_or_else(PoisonError::into_inner)`.
- In `crates/tero-app/src/app/`, `update.rs` only routes messages. Each
  area keeps its handlers in its own file.
- No `use super::*` outside tests.
- Never log or keep a password or key in plain text.
- Add a new dependency only when it earns its size. Explain it in the
  pull request.

### Live SSH tests

Some tests need a real OpenSSH server and are ignored by default:

```sh
TERO_TEST_HOST=127.0.0.1 TERO_TEST_PORT=22 TERO_TEST_USER=$USER \
TERO_TEST_KEY=~/.ssh/id_ed25519 cargo test -p tero-core -- --ignored
```

## Commits and pull requests

- Keep one change to one pull request, and keep its history readable.
- Write commit messages in the imperative, with a short first line
  ("Add a group picker to the host form") and an explanation below if
  needed.
- Add a line to [CHANGELOG.md](CHANGELOG.md) under "Unreleased" when the
  change is one a user would notice.

## Licence

Tero is licensed under GPL-3.0-or-later. By sending a contribution, you
agree that it is licensed under the same terms.

## Conduct

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

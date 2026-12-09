# Contributing to Ophan

Ophan is a Rust application that renders with GPUI through gpui-kit. It targets
Windows, macOS, and Linux, so a change that only compiles on your machine is not
finished yet.

## Setup

You need a Rust toolchain with edition 2024 support (1.85 or newer).

On Debian and Ubuntu, install the GPUI build packages listed in
[README.md](README.md#linux-build-packages).

```bash
cargo run
```

The dev profile builds the workspace at opt-level 1 and dependencies at
opt-level 2, so a debug run stays responsive.

## Before opening a pull request

```bash
cargo check --all-targets
cargo test --test integration
cargo clippy --all-targets
```

`cargo check --all-targets` is the important one for cross-platform work: it
compiles the macOS and Linux backends through their `cfg`-gated modules. CI runs
it on all three platforms. CI runs the integration suite on Windows only.

Format the files you change (`rustfmt --edition 2024 <file>`). Do not reformat
unrelated files in the same pull request; the diff should stay readable.

## Project layout

```
src/
  app/          OphanApp entity, window shell, chrome, modals, keyboard shortcuts
  features/     One module per workspace, each with state.rs (actions),
                data.rs (collection/backends), view.rs (rendering), and
                components/ where the workspace has its own widgets
  shared/       Cross-cutting code: platform backends, formatting, paths,
                styles, and reusable ui widgets
tests/integration/  Tests that call platform APIs against the host
```

Each feature's OS-specific code sits in the `#[cfg]`-gated `platform` module of
its `data.rs`; shared backends do the same in `shared/`.

## How to make a change

- Follow the layers above. A feature view reads state and calls components; a
  component renders. Platform calls belong in the feature's `data.rs` or in
  `shared/`, inside the `#[cfg]`-gated `platform` module.
- Keep one source of truth per value. Sampling intervals, history lengths, and
  colors already have a home; extend it instead of adding a second constant.
- Every platform backend must at least compile for the other platforms. When a
  feature is unavailable, disable it in the UI or show the existing notice
  instead of returning empty data.
- Match the surrounding style. Small helpers are preferred over new
  abstractions, and a new dependency needs a reason in the pull request.
- Fix the shared function, not each caller, when a bug affects several pages.

## Tests

- Add an integration test in `tests/integration/` when the change touches a
  platform API or a parser with more than one branch.
- Hardware-dependent cases should tolerate the machine they run on: skip or
  assert a range instead of assuming a specific adapter count or sensor list.
- `[lib] test = false`, so inline `#[cfg(test)]` modules do not run with
  `cargo test`. Put tests where they actually execute.

## Commits and pull requests

Use Conventional Commits, matching the existing history:

```
feat: add Linux startup entry editing
fix: keep port table selection after refresh
refactor: split the process dock into its own component
```

Describe why the change exists, which platforms it was tested on, and anything
you could not verify locally.

## License

By contributing, you agree that your work is released under the Apache
License 2.0, the same license as the project ([LICENSE](LICENSE)).

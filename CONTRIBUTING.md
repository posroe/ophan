# Contributing to Ophan

Ophan is a Rust application that renders with GPUI through gpui-kit. It targets
Windows, macOS, and Linux, so work that only compiles on your machine is not
finished yet.

## Setup

You need a Rust toolchain with edition 2024 support (1.85 or newer).

On Debian and Ubuntu, install the GPUI build packages listed in
[README.md](README.md#linux-build-packages).

```bash
cargo run
```

The dev profile builds the crate at opt-level 1 and its dependencies at
opt-level 2, so a debug run stays responsive.

## Before opening a pull request

```bash
cargo check --all-targets
cargo test --test integration
cargo clippy --all-targets
```

`cargo check --all-targets` compiles the macOS and Linux backends through their
`cfg`-gated modules, and CI runs it on all three platforms. CI runs the
integration suite on Windows only, so run it locally before you push.

Format the files you change (`rustfmt --edition 2024 <file>`), and leave the rest
of the tree alone.

## Project layout

```
src/
  app/          OphanApp entity, window shell, chrome, modals, keyboard shortcuts
  features/     One module per workspace, usually with state.rs (actions),
                data.rs (collection/backends), view.rs (rendering), and
                components/ where the workspace has its own widgets
  shared/       Cross-cutting code: platform backends, formatting, paths,
                styles, and reusable ui widgets
tests/integration/  Tests that call platform APIs against the host
```

OS-specific feature code sits in the `#[cfg]`-gated `platform` module of that
feature's `data.rs`. Shared backends do the same in `shared/`.

## How to make a change

- Keep the structure above. Feature views read state and call components;
  components render. Platform calls belong in the feature's `data.rs` or in
  `shared/`, inside the `platform` module.
- Name a file for what it holds (`ports`, `services`) and a function for what it
  does (`collect_network_ports`, `parse_lsof_output`, `render_ports`).
- Keep one source of truth per value. Sampling intervals, history lengths, and
  colors already have a home; extend it instead of adding a second constant.
- Every backend must compile on all three platforms, even when it only runs on
  one. When a feature is unavailable, disable it in the UI or show the existing
  unsupported notice, and do not return empty data.
- Match the surrounding style. Prefer a small helper over a new abstraction, and
  explain any new dependency in the pull request.
- When a bug affects several pages, fix the shared function once.

## Tests

- Add an integration test in `tests/integration/` when the change touches a
  platform API or a parser with more than one branch.
- Hardware-dependent cases should tolerate the machine they run on: skip or
  assert a range instead of assuming a specific adapter count or sensor list.
- `[lib] test = false`, so inline `#[cfg(test)]` modules never run under
  `cargo test`. Put tests where they run.

## Commits and pull requests

Use Conventional Commits, matching the existing history:

```
feat: add Linux startup entry editing
fix: keep port table selection after refresh
refactor: move the ports workspace under features/
```

Describe why the change exists, which platforms it was tested on, and anything
you could not verify locally.

## License

By contributing, you agree that your work is released under the Apache
License 2.0, the same license as the project ([LICENSE](LICENSE)).

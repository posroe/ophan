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
cargo check --workspace --all-targets
cargo test -p ophan-app --test integration
cargo clippy --workspace --all-targets
```

`cargo check --workspace --all-targets` compiles the macOS and Linux backends through their
`cfg`-gated modules, and CI runs it on all three platforms. CI runs the
integration suite on Windows only, so run it locally before you push.

Format the files you change (`rustfmt --edition 2024 <file>`), and leave the rest
of the tree alone.

## Project layout

```
crates/
  app/          ophan-app: the application and the `ophan` binary.
    src/
      app/          OphanApp entity, window shell, chrome, modals, keyboard shortcuts,
                    and one `<feature>.rs` per workspace implementing its host trait
      shared/       Re-exports of the workspace crates plus app-local capability policy
    tests/integration/  Tests that call platform APIs against the host
    build.rs        Windows icon resource
  core/         ophan-core: platform-independent formatting, paths, sorting.
  memory/       ophan-memory: memory optimizer state, host trait, and views.
  platform/     ophan-platform: host OS backends (platform, services, GPU, process control).
                Must not depend on the app or on any feature.
  ports/        ophan-ports: network port discovery, state, and view.
  services/     ophan-services: service discovery and control, state, and view.
  settings/     ophan-settings: persisted preferences, settings and system views.
  startup/      ophan-startup: login item and autostart discovery, state, and view.
  system/       ophan-system: system workbench state and view.
  tasks/        ophan-tasks: process table, filters, selection, and control actions.
  telemetry/    ophan-telemetry: collection, snapshots, history, channels, and views.
  traces/       ophan-traces: flight trace recording, export, and replay views.
  ui/           ophan-ui: design system, theme, motion, widgets, icon cache.
```

Each feature crate owns its state and view behind an `XHost` trait; the views are
generic over that trait. `app` implements the traits for `OphanApp` in
`crates/app/src/app/<feature>.rs` and wires the shell, so no feature reaches back
into the app. OS-specific code sits in the `#[cfg]`-gated `platform` module of a
backend crate, or in `crates/platform` when more than one feature needs it.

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
refactor: move the ports workspace into crates/ports
```

Describe why the change exists, which platforms it was tested on, and anything
you could not verify locally.

## License

By contributing, you agree that your work is released under the Apache
License 2.0, the same license as the project ([LICENSE](LICENSE)).

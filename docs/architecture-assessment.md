# Architecture Assessment: Cross-Platform Support

**Date:** 2026-12-08
**Scope:** Ophan 0.1.0, `src/` and `tests/`
**Goal:** Run the application on macOS and Linux in addition to Windows.
**Method:** Static analysis of the repository, plus a baseline build and test run on Windows 11 (Rust toolchain present, 32 integration tests passing). No macOS or Linux machine was available for this assessment.

## Summary

The infrastructure layer already follows a partial platform split: six modules keep their public API outside a private platform module and provide `#[cfg(not(windows))]` stubs. The remaining work is to close the gaps that prevent a non-Windows build, replace the stubs with real Unix backends where the operating system exposes an equivalent API, and make the interface state which features are unavailable instead of showing empty tables.

One module, `gpu.rs`, has no platform gate at all and imports `windows_sys` unconditionally, so the crate cannot compile off Windows today.

## Findings

### F1. GPU module blocks non-Windows builds

`src/infra/gpu.rs` is 899 lines with no `cfg` attribute. It imports `windows_sys::Win32` at lines 6-7 and defines `GpuMonitor` at line 771. `Cargo.toml` declares `windows-sys` only under `[target.'cfg(windows)'.dependencies]`, so the import fails on macOS and Linux. `GpuMonitor::new()` is called unconditionally from `src/app.rs` (line 20 and collector setup).

### F2. Data directories assume `%APPDATA%`

`src/infra/settings.rs:34` builds the settings path from `APPDATA`, and `settings.rs:60` returns an error when the variable is missing. `src/infra/telemetry.rs:332` uses `APPDATA` for the traces directory and falls back to the system temp directory. Neither matches the platform conventions on macOS (`~/Library/Application Support`) or Linux (`$XDG_DATA_HOME` or `~/.local/share`).

### F3. Platform stubs exist but return empty data

The following modules already expose a `platform` submodule with a non-Windows stub:

| Module | Windows code | Non-Windows stub |
| --- | --- | --- |
| `app_icon.rs` | lines 108-381 | empty icon, no-op window icon |
| `memory_optimizer.rs` | lines 239-682 | zeroed memory detail, skipped stage |
| `ports.rs` | lines 198-421 | empty port list |
| `services.rs` | lines 162-449 | empty list, errors on start/stop |
| `startup.rs` | lines 253-553 | empty list, error on open |
| `win_proc.rs` | lines 56-321 | no priority, affinity, suspend, or termination |

`gpu.rs` has no stub. `telemetry.rs` relies on `sysinfo` for process and host data and is already portable, but its snapshot embeds `WindowsMemoryDetail` (`telemetry.rs:16`, `telemetry.rs:205`).

### F4. No capability model

The interface has no way to distinguish "supported but empty" from "not supported on this platform". `pages/services.rs` uses Windows-specific copy in the workspace description, empty state, and button tooltips (lines 25, 119, 246, 267, 367, 377). `pages/telemetry/thermals.rs:40` and `pages/telemetry/gpu.rs:46` also mention Windows directly. Keyboard handling in `layouts/shell.rs:45` reads `mods.control`, and `layouts/title_nav.rs:51` prints `Ctrl+{n}`, which does not match the Command key convention on macOS.

### F5. No tests run off Windows

`tests/integration/main.rs` gates every test module behind `#[cfg(windows)]`. On macOS and Linux the suite compiles to an empty binary, so a cross-platform regression would not be caught by tests. Pure logic in `format`, `ports` parsers, `startup` parsing, and `theme` is platform-independent and can run everywhere.

### F6. No continuous integration

The repository has no `.github/workflows` directory. The remote is `github.com/posroe/ophan`. Since this machine runs Windows only, CI is the only way to verify macOS and Linux builds.

### F7. Platform-specific protection rules

`win_proc.rs:52` defines `is_protected_pid` as an unconditional Windows PID list. The shared `terminate_process_tree` (lines 374-426) depends on it. On Unix, PID 1, the current process, and the session leader need protection instead.

## Target architecture

Keep the current pattern rather than introducing a trait hierarchy. Each domain module keeps its public API and pure logic at the top level and moves operating-system code into a private `platform` module selected by `cfg`. Two new shared modules support the split:

- `infra::platform` exposes a `Platform` enum and a `Capabilities` struct. Capabilities are computed at startup and consumed by the UI, not by the backends.
- `infra::paths` centralizes the data directory. Settings and traces both use it.

```
src/infra/
  platform.rs    Platform enum, Capabilities, capabilities()
  paths.rs       data_dir(), traces_dir()
  ports.rs       shared types and filters + platform backends
  services.rs    shared types and filters + platform backends
  startup.rs     shared types and filters + platform backends
  win_proc.rs    process controls + platform backends
  gpu.rs         shared samples/types + platform backends
  ...
```

Planned capability matrix:

| Feature | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Process list, sorting, tree view | yes | yes | yes |
| Priority | yes | yes | yes |
| Affinity | yes | no | yes |
| Suspend / resume | yes | yes | yes |
| Terminate process tree | yes | yes | yes |
| Efficiency mode, working set trim | yes | no | no |
| Ports | yes | yes via `lsof` | yes via `/proc` |
| Services | yes | yes via `launchctl` | yes via `systemctl` |
| Startup entries | yes | yes via LaunchAgents | yes via XDG autostart |
| Memory optimizer | yes | deferred | deferred |
| GPU engine utilization | yes | deferred | deferred |
| Thermals | yes | deferred | deferred |

The deferred rows have no portable public API on macOS, and Linux coverage would be partial (vendor-specific). They are outside this refactor until a separate decision is made.

## Constraints and risks

1. **No local non-Windows verification.** Every macOS and Linux change must be verified through GitHub Actions. This requires pushing the working branch and enabling workflows for the repository.
2. **gpui-kit platform support is unproven for this app.** gpui-kit 0.12 (Apache-2.0) wraps GPUI, which supports macOS and Linux, but the first CI run is the real test. Linux needs system packages and a working Wayland or X11 session for runtime; `cargo check` needs the development headers at minimum.
3. **Linux services assume systemd.** Distributions without systemd would report the capability as unavailable.
4. **macOS service and startup control may prompt for permissions.** The backend must surface those errors rather than fail silently.
5. **Test coverage on Unix is limited at first.** Pure parsers can be tested on Windows with fixtures; backend smoke tests run only in CI.
6. **`cargo fmt --check` is not clean on the current tree.** Formatting is not part of the verification gate for this refactor.

## Open decisions for the owner

1. Confirm the parity assumption: implement every feature that has a reasonable public OS API, and mark the rest unsupported in the interface.
2. Confirm that GPU engine data, thermals, and the memory optimizer stay out of scope for macOS and Linux for now.
3. Confirm Linux targets: systemd distributions with XDG-compliant desktops, and Ubuntu 24.04 as the CI baseline.
4. Confirm GitHub Actions as the verification environment for macOS and Linux.

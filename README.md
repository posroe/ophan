<p align="center">
  <img src=".github/assets/icon.png" alt="Ophan logo" width="98">
</p>

<h1 align="center">Ophan</h1>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-2024%20edition-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024 edition"></a>
  <a href="https://gpui-kit.com/"><img src="https://img.shields.io/badge/gpui--kit-0.12-6f42c1?style=flat-square" alt="gpui-kit 0.12"></a>
  <a href="https://github.com/posroe/ophan"><img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-4d4d4d?style=flat-square" alt="Platform: Windows, macOS, and Linux"></a>
  <img src="https://img.shields.io/badge/version-0.1.0--alpha.1-blue?style=flat-square" alt="Version 0.1.0-alpha.1">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-blue?style=flat-square&logo=apache&logoColor=white" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <img src=".github/assets/preview.png" alt="Ophan logo">
</p>

Ophan is a system monitoring and management application for Windows, macOS, and Linux. It is written in Rust and rendered with GPUI through the gpui-kit library. Process inspection, host telemetry, network ports, services, startup entries, and system tools share a single window.

## Platform support

| Feature                           | Windows | macOS                       | Linux                  |
| --------------------------------- | ------- | --------------------------- | ---------------------- |
| Process list, sorting, tree view  | yes     | yes                         | yes                    |
| Priority                          | yes     | yes                         | yes                    |
| Affinity                          | yes     | no                          | yes                    |
| Suspend and resume                | yes     | yes                         | yes                    |
| Terminate process tree            | yes     | yes                         | yes                    |
| Efficiency mode, working set trim | yes     | no                          | no                     |
| Ports                             | yes     | yes, via `lsof`             | yes, via `/proc`       |
| Services                          | yes     | yes, via `launchctl`        | yes, via `systemctl`   |
| Startup entries                   | yes     | read-only, via LaunchAgents | yes, via XDG autostart |
| Memory optimizer                  | yes     | unavailable                 | unavailable            |
| GPU engine utilization            | yes     | unavailable                 | unavailable            |
| Thermals                          | yes     | unavailable                 | unavailable            |

Unavailable features are disabled in the interface or show a notice instead of returning empty data. On Linux, the Services workspace is hidden when `systemctl` is not installed. On macOS, ports are empty when `lsof` is not available.

## Features

### Tasks

The process table lists every process on the machine in tree or flat view, with filters and a search field. Columns can be sorted by CPU, memory, name, or PID, and rows can be pinned to the top.

Selecting a process opens an inspector with the available actions for the current platform: change priority, set per-core CPU affinity on Windows and Linux, suspend or resume execution, open the executable location, enable efficiency mode on Windows, trim the working set on Windows, or terminate the process together with its child processes.

### Telemetry

Six channels cover CPU, memory, GPU, storage, network, and thermals. Each channel keeps a rolling history of 90 samples and shows the current reading next to the graph.

- CPU: utilization per logical core
- Memory: physical memory, working sets, standby list, and commit charge
- GPU: engine utilization and VRAM per adapter, read from DXGI and PDH on Windows
- Storage and network: read/write throughput and transfer volume
- Thermals: readings from ACPI sensors exposed by the firmware on Windows

GPU and thermal readings are not available on macOS or Linux. Both channels remain visible in the rail and show an unavailable notice on those platforms.

The sampling interval can be set to 250 ms, 500 ms, 1 second, or 2 seconds.

### Ports

Active TCP and UDP endpoints are listed with connection state, port number, remote address, and the process that owns the socket. The table supports filtering by protocol and state, and sorting by column.

Sockets are read from the IP Helper API on Windows, from `/proc/net` and `/proc/<pid>/fd` on Linux, and from `lsof` on macOS.

### Services

Installed services are read from the Service Control Manager on Windows, from `systemctl` on Linux, and from `launchctl` on macOS. Services can be started, stopped, and restarted from this page.

On Linux the list is limited to units reported by `systemctl list-units --type=service --all`. On macOS the list contains every job reported by `launchctl list`, and start or restart runs `launchctl kickstart -k` in the current user domain.

### Startup

Startup entries are collected from the registry Run keys and the Startup folder on Windows, from XDG autostart files on Linux, and from LaunchAgents on macOS. Each entry shows whether it launches at sign-in.

On Windows and Linux an entry can be enabled or disabled. On macOS LaunchAgents are read-only in Ophan; editing them requires `launchctl` or direct changes to the property list, and system agents are never modified.

### System

This workspace contains four sections.

- Memory is a memory management tool that runs a sequence of stages: trim working sets, purge standby list, flush modified list, clear system file cache, combine memory lists, and defragment memory. Each stage can be toggled, and the tool keeps a process exclusion list and a run history. It can run on demand or on an automatic schedule. This section is available on Windows only.
- Traces is a flight recorder that captures up to 3,600 telemetry samples per session and exports them to JSON for later replay.
- Preferences controls the light or dark theme, the sampling interval, the default process view, and the footer telemetry display.
- System & Shortcuts shows the keyboard shortcuts, host information, and the privilege level of the current session.

## Requirements

- Windows 10 or Windows 11, macOS, or a Linux desktop with an X11 or Wayland session
- A Rust toolchain with edition 2024 support (Rust 1.85 or newer)
- Standard user rights are enough for most features. Some Memory optimizer stages require administrator rights and report a Needs admin status instead of running partially. On Linux, starting or stopping a system service may require elevated privileges depending on the unit.

### Linux build packages

GPUI needs the following development packages on Debian and Ubuntu. The CI workflow installs the same list.

```bash
sudo apt-get update
sudo apt-get install -y \
  libasound2-dev \
  libfontconfig1-dev \
  libwayland-dev \
  libx11-xcb-dev \
  libxcb-randr0-dev \
  libxcb-shape0-dev \
  libxcb-xfixes0-dev \
  libxcb-xkb-dev \
  libxcb1-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  libvulkan-dev
```

## Install

Release packages are attached to the GitHub releases. The release workflow builds one package per platform when a `v*` tag is pushed.

- Windows: run `ophan_<version>_x64-setup.exe`. It installs for the current user and does not need administrator rights. The uninstaller can remove the data in `%APPDATA%\Ophan` on request.
- macOS: open the `.dmg` and drag Ophan to Applications.
- Linux: `sudo apt install ./ophan_<version>_amd64.deb`.

The packages are not code signed. On Windows, SmartScreen may ask for confirmation before running the installer. On macOS, the first launch is blocked by Gatekeeper; use Right-click > Open, or run `xattr -dr com.apple.quarantine /Applications/Ophan.app`.

## Build and run

On Windows:

```powershell
git clone <repository-url>
cd ophan
cargo build --release
.\target\release\ophan.exe
```

On macOS and Linux:

```bash
git clone <repository-url>
cd ophan
cargo build --release
./target/release/ophan
```

For development, `cargo run` works as usual. The dev profile uses opt-level 1 for the workspace and opt-level 2 for dependencies to shorten startup time.

To build an installer for the current platform:

```bash
cargo install cargo-packager --locked
cd crates/app
cargo build --release
cargo packager --release --formats nsis
```

Use `--formats app,dmg` on macOS and `--formats deb` on Linux. The output is written to `crates/app/dist/`.

## Keyboard shortcuts

The primary modifier is Control on Windows and Linux and Command on macOS.

| Key                          | Action                                               |
| ---------------------------- | ---------------------------------------------------- |
| Ctrl/Cmd + 1                 | Switch to Tasks                                      |
| Ctrl/Cmd + 2                 | Switch to Telemetry                                  |
| Ctrl/Cmd + 3                 | Switch to Ports                                      |
| Ctrl/Cmd + 4                 | Switch to Services                                   |
| Ctrl/Cmd + 5                 | Switch to Startup                                    |
| Ctrl/Cmd + 6 or Ctrl/Cmd + , | Switch to System                                     |
| Ctrl/Cmd + F                 | Focus the search field of the active table           |
| Ctrl/Cmd + M                 | Run a quick memory cleanup                           |
| Up / Down                    | Move the selection in the active table               |
| Delete                       | Confirm termination of the selected process in Tasks |
| Esc                          | Clear the selection or close the inspector           |

Shortcuts for unavailable workspaces and Memory actions are ignored or disabled on platforms without that backend.

## Data locations

Ophan stores its files in one directory per platform.

- Windows: `%APPDATA%\Ophan`
- macOS: `~/Library/Application Support/Ophan`
- Linux: `$XDG_DATA_HOME/Ophan`, or `~/.local/share/Ophan` when `XDG_DATA_HOME` is unset

The directory contains:

- `settings.json`, which holds the theme, sampling interval, default view, and Memory optimizer options.
- `traces/`, which holds exported telemetry files named `ophan-trace-*.json`.

Both are created on the first save. Deleting the folder restores the default configuration.

## Project layout

```
crates/
  app/          ophan-app: OphanApp entity, host-trait wiring, chrome, `ophan` binary
  core/         ophan-core: platform-independent formatting, paths, sorting
  memory/       ophan-memory: memory optimizer state, host trait, and views
  platform/     ophan-platform: host OS backends (platform, services, GPU, process control)
  ports/        ophan-ports: network port discovery, state, and view
  services/     ophan-services: service discovery and control, state, and view
  settings/     ophan-settings: persisted preferences, settings and system views
  startup/      ophan-startup: login item and autostart discovery, state, and view
  system/       ophan-system: system workbench state and view
  tasks/        ophan-tasks: process table, filters, selection, and control actions
  telemetry/    ophan-telemetry: collection, snapshots, history, channels, and views
  traces/       ophan-traces: flight trace recording, export, and replay views
  ui/           ophan-ui: design system, theme, motion, widgets, icon cache
```

Each feature crate owns its state and view behind an `XHost` trait. `app` implements
those traits for `OphanApp` and wires the shell, so a feature only depends on what it
actually needs.

Repository root holds only the workspace manifest, docs, and repository assets.

## Testing

Tests are integration tests that parse fixtures and call platform APIs against the host machine.

```bash
cargo test -p ophan-app --test integration
```

Integration tests are gated to Windows. The GitHub Actions workflow in `.github/workflows/ci.yml` runs `cargo check --workspace --all-targets` and the integration suite on `windows-latest`, `macos-latest`, and `ubuntu-latest`, so the Unix backends are compiled and the parser tests run on every push and pull request.

Some cases depend on hardware and session privileges, such as the number of GPU adapters or the thermal sensors exposed by the firmware.

## Limitations

- GPU engine utilization and thermals use DXGI, PDH, and ACPI and are available on Windows only. macOS and Linux show an unavailable notice for those channels.
- The Memory optimizer works with Windows memory management APIs. The section is disabled on macOS and Linux.
- Efficiency mode and working set trimming are Windows-only. CPU affinity is available on Windows and Linux. macOS has no per-process affinity interface, so the affinity controls are hidden there.
- On macOS, LaunchAgents are read-only and services are managed as launchd jobs, so display names are the launchd labels.
- On Linux, the Services workspace depends on `systemctl` and the session bus. Systems without systemd do not expose that workspace.
- Temperature readings on Windows appear only for sensors reported by the firmware and driver, so machines without such sensors leave the Thermals channel empty.

## License

Released under the Apache License, Version 2.0. The full text is in [LICENSE](LICENSE).

Copyright 2026 Ophan contributors.

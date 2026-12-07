<p align="center">
  <img src="assets/icon.png" alt="Ophan logo" width="128">
</p>

<h1 align="center">Ophan</h1>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-2024%20edition-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024 edition"></a>
  <a href="https://gpui-kit.com/"><img src="https://img.shields.io/badge/gpui--kit-0.12-6f42c1?style=flat-square" alt="gpui-kit 0.12"></a>
  <a href="https://www.microsoft.com/windows"><img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4?style=flat-square&logo=windows11&logoColor=white" alt="Platform: Windows 10 and 11"></a>
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=flat-square" alt="Version 0.1.0">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-blue?style=flat-square&logo=apache&logoColor=white" alt="License: Apache 2.0"></a>
</p>

Ophan is a system monitoring and management application for Windows. It is written in Rust and rendered with GPUI through the gpui-kit library. Process inspection, host telemetry, network ports, Windows services, startup entries, and memory management tools share a single window.

## Features

### Tasks

The process table lists every process on the machine in tree or flat view, with filters and a search field. Columns can be sorted by CPU, memory, name, or PID, and rows can be pinned to the top.

Selecting a process opens an inspector with the available actions: change priority, set per-core CPU affinity, suspend or resume execution, open the executable location, enable efficiency mode, trim the working set, or terminate the process together with its child processes.

### Telemetry

Six channels cover CPU, memory, GPU, storage, network, and thermals. Each channel keeps a rolling history of 90 samples and shows the current reading next to the graph.

- CPU: utilization per logical core
- Memory: physical memory, working sets, standby list, and commit charge
- GPU: engine utilization and VRAM per adapter, read from DXGI and PDH
- Storage and network: read/write throughput and transfer volume
- Thermals: readings from ACPI sensors exposed by the firmware

The sampling interval can be set to 250 ms, 500 ms, 1 second, or 2 seconds.

### Ports

Active TCP and UDP endpoints are listed with connection state, port number, remote address, and the process that owns the socket. The table supports filtering by protocol and state, and sorting by column.

### Services

Installed Windows services are read from the Service Control Manager, including state and start type. Services can be started, stopped, and restarted from this page.

### Startup

Startup entries are collected from the registry Run keys, the Startup folder, and StartupApproved state. Each entry can be enabled or disabled, and its file location opened in Explorer.

### System

This workspace contains four sections.

- Memory is a memory management tool that runs a sequence of stages: trim working sets, purge standby list, flush modified list, clear system file cache, combine memory lists, and defragment memory. Each stage can be toggled, and the tool keeps a process exclusion list and a run history. It can run on demand or on an automatic schedule.
- Traces is a flight recorder that captures up to 3,600 telemetry samples per session and exports them to JSON for later replay.
- Preferences controls the light or dark theme, the sampling interval, the default process view, and the footer telemetry display.
- System & Shortcuts shows the keyboard shortcuts, host information, and the privilege level of the current session.

## Requirements

- Windows 10 or Windows 11
- A Rust toolchain with edition 2024 support (Rust 1.85 or newer)
- Standard user rights are enough for most features. Some Memory optimizer stages require administrator rights and report a Needs admin status instead of running partially.

## Build and run

```powershell
git clone <repository-url>
cd ophan
cargo build --release
.\target\release\ophan.exe
```

For development, `cargo run` works as usual. The dev profile uses opt-level 1 for the workspace and opt-level 2 for dependencies to shorten startup time.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| Ctrl + 1 | Switch to Tasks |
| Ctrl + 2 | Switch to Telemetry |
| Ctrl + 3 | Switch to Ports |
| Ctrl + 4 | Switch to Services |
| Ctrl + 5 | Switch to Startup |
| Ctrl + 6 or Ctrl + , | Switch to System |
| Ctrl + F | Focus the search field of the active table |
| Ctrl + M | Run a quick memory cleanup |
| Up / Down | Move the selection in the active table |
| Delete | Confirm termination of the selected process in Tasks |
| Esc | Clear the selection or close the inspector |

## Data locations

Ophan stores its files under `%APPDATA%\Ophan`.

- `settings.json` holds the theme, sampling interval, default view, and Memory optimizer options.
- `traces\` holds exported telemetry files named `ophan-trace-*.json`.

Both are created on the first save. Deleting the folder restores the default configuration.

## Project layout

```
src/
  app.rs          Application state and event wiring
  components/     Shared UI pieces such as the process table, graphs, and channel rail
  infra/          Windows API access and data collectors: telemetry, gpu, ports, services, startup
  layouts/        Window shell, navigation bar, and modals
  pages/          Screens for each workspace
  styles/         Theme and motion values
tests/integration/  Test suite that exercises hardware and Windows APIs
```

## Testing

The test suite lives in the integration harness because it calls Windows APIs and reads data from the host machine.

```powershell
cargo test --test integration
```

Some cases depend on hardware and session privileges, such as the number of GPU adapters or the thermal sensors exposed by the firmware.

## Limitations

Ophan runs on Windows only and calls the platform APIs directly. GPU readings require a driver that supports DXGI and PDH. Temperature readings appear only for sensors reported by the firmware and driver, so machines without such sensors leave the Thermals channel empty.

## License

Released under the Apache License, Version 2.0. The full text is in [LICENSE](LICENSE).

Copyright 2026 Ophan contributors.

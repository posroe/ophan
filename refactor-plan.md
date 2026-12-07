# Refactoring Plan: Cross-Platform Support

**Source:** [docs/architecture-assessment.md](docs/architecture-assessment.md)
**Created:** 2026-12-08
**Target:** Ophan builds and runs on Windows, macOS, and Linux, with Unix backends for every feature that has a reasonable public OS API and an interface that states when a feature is unavailable.

## Pre-flight Checks

- [ ] Baseline `cargo test --test integration` passes on Windows (verified 32/32 on 2026-12-08)
- [ ] Working branch `refactor/cross-platform` created from `master`
- [ ] Remote `origin` reachable, GitHub Actions enabled for `posroe/ophan`
- [ ] Owner confirms the four open decisions in the assessment

## Verification

- Tests (Windows): `cargo test --test integration`
- Type check (all hosts): `cargo check --all-targets`
- macOS and Linux: GitHub Actions workflow added in Chunk 1, both hosts run `cargo check --all-targets`
- Lint: not configured; skip. `cargo fmt --check` is not clean at baseline and is not a gate.

## Chunk 1: Portable build foundation

**Why:** F1, F2, F6. The crate must compile off Windows and store data in the right place before Unix backends can be added.
**Entry criteria:** Pre-flight complete.
**Steps:**
1. Create `src/infra/paths.rs` with `data_dir() -> Option<PathBuf>` and `traces_dir() -> PathBuf`. Use `APPDATA` on Windows, `$HOME/Library/Application Support` on macOS, and `$XDG_DATA_HOME` or `$HOME/.local/share` on Linux; append `Ophan`.
2. Create `src/infra/platform.rs` with `Platform` (Windows, MacOs, Linux), `Capabilities` (booleans for `process_control`, `affinity`, `efficiency_mode`, `memory_optimizer`, `gpu_engines`, `thermals`, `ports`, `services`, `startup`), and `capabilities()`. Set Windows values to the current behavior. On macOS and Linux start every flag at false and flip each one in the chunk that lands its backend, so the interface never claims a stub.
3. Register both modules in `src/infra/mod.rs`.
4. Replace the `APPDATA` logic in `src/infra/settings.rs` (`settings_file_path`, `save`) and `src/infra/telemetry.rs` (`traces_dir`) with `paths::data_dir()`.
5. In `src/infra/gpu.rs`, move `windows_sys` imports and Windows-only code into `#[cfg(windows)] mod platform`. Add `#[cfg(not(windows))]` with a `GpuMonitor::new()` that reports no adapters and returns empty samples. Keep `GpuSample`, `GpuAdapterInfo`, and the pure parser functions at module level with their existing tests.
6. Add `.github/workflows/ci.yml` with `windows-latest`, `macos-latest`, and `ubuntu-latest`. Install the GPUI Linux build dependencies on Ubuntu as discovered from the first run. Run `cargo check --all-targets` on all three, and `cargo test --test integration` on Windows.
7. Run the Windows verification suite, push the branch, and confirm all three CI jobs pass. If gpui-kit fails to build on a host, stop and report the error instead of adding workarounds.
**Exit criteria:** Windows tests pass; CI is green on all three hosts.
**Commit message:** `build: make the crate portable and add CI matrix`

## Chunk 2: Capability-driven interface

**Depends on:** Chunk 1
**Why:** F3, F4. Unsupported features currently look like empty data, and the copy and shortcuts assume Windows.
**Entry criteria:** Chunk 1 complete; CI green.
**Steps:**
1. Rename `WindowsMemoryDetail` to `MemoryDetail` in `src/infra/memory_optimizer.rs` and `src/infra/telemetry.rs`, including the `mem_detail` field type. No behavior change.
2. In `src/pages/mod.rs`, map each `Workspace` and `TelemetryChannel` to the relevant capability.
3. In `src/layouts/title_nav.rs`, disable workspace tabs whose capability is false: no hover highlight, no click action, tooltip reads `{label} is not available on {platform}`. Keep the tab visible so the Ctrl/Cmd number order stays stable.
4. In `src/layouts/shell.rs` and `src/layouts/title_nav.rs`, read `modifiers.platform` instead of `modifiers.control` and label shortcuts with `Cmd` on macOS and `Ctrl` elsewhere.
5. Add one shared unsupported-state element and use it in `src/pages/services.rs`, `src/pages/startup.rs`, `src/pages/ports.rs`, and the GPU and thermals channels under `src/pages/telemetry/` when the capability is false. Replace Windows-specific copy in those pages with neutral wording.
6. In `src/pages/system.rs` and `src/pages/lab/memory/`, hide the Memory section when `memory_optimizer` is false and keep Traces and Preferences visible.
7. Verify on Windows that every tab still works and the unsupported state can be seen by temporarily forcing a capability to false.
**Exit criteria:** Windows tests pass; manual check of each workspace; CI green.
**Commit message:** `feat: gate workspaces and copy behind platform capabilities`

## Chunk 3: Unix process control

**Depends on:** Chunk 1
**Why:** F3, F7. Process management is the core feature and currently returns errors on Unix.
**Entry criteria:** Chunk 1 complete; CI green.
**Steps:**
1. Add `libc` under `[target.'cfg(unix)'.dependencies]` in `Cargo.toml`.
2. In `src/infra/win_proc.rs`, split the private `imp` module into `#[cfg(windows)]` and `#[cfg(unix)]` versions. Keep the existing Windows code unchanged.
3. Implement the Unix version: priority with `setpriority`/`getpriority`, suspend and resume with `kill(SIGSTOP/SIGCONT)`, termination with `SIGKILL`, and `collect_windowed_pids` returning an empty set.
4. Implement affinity with `sched_getaffinity`/`sched_setaffinity` on Linux. Return `None` and an unsupported error on macOS.
5. Make `is_protected_pid` platform-aware: keep the Windows list, and on Unix protect PID 1 and `std::process::id()`.
6. Return an unsupported error for `trim_single_process` and `set_efficiency_mode` on Unix.
7. Set `process_control` to true on both Unix hosts and `affinity` to true on Linux only in `platform::capabilities()`.
8. Add unit tests for the shared tree-order logic in `terminate_process_tree` that run on all hosts; keep backend calls untested locally.
**Exit criteria:** Windows tests pass; CI green on macOS and Linux; no `unsafe` outside the platform module.
**Commit message:** `feat: implement Unix process controls`

## Chunk 4: Unix network ports

**Depends on:** Chunk 1
**Why:** F3. The Ports workspace returns an empty list off Windows.
**Entry criteria:** Chunk 1 complete; CI green.
**Steps:**
1. In `src/infra/ports.rs`, keep `NetworkPortEntry`, filtering, sorting, and formatting at module level. Add `#[cfg(target_os = "linux")]` and `#[cfg(target_os = "macos")]` platform implementations.
2. Linux: parse `/proc/net/tcp`, `tcp6`, `udp`, and `udp6`, then resolve inode to PID by scanning `/proc/<pid>/fd` symlinks. Expose the line parser as a pure function.
3. macOS: run `lsof -nP -iTCP -iUDP -FpcPnT` and parse the field output. Expose the parser as a pure function and return an empty list when `lsof` is missing.
4. Add fixture-based unit tests for both parsers that run on Windows.
5. Set `ports` to true on both Unix hosts in `platform::capabilities()`.
6. Verify the Ports workspace on Windows is unchanged and CI is green on both Unix hosts.
**Exit criteria:** Windows tests pass; new parser tests pass; CI green.
**Commit message:** `feat: add Linux and macOS port enumeration`

## Chunk 5: Unix startup entries

**Depends on:** Chunk 1, Chunk 2
**Why:** F3. The Startup workspace returns an empty list off Windows.
**Entry criteria:** Chunk 2 complete; CI green.
**Steps:**
1. Split `src/infra/startup.rs`'s `platform` module into Windows, Linux, and macOS implementations.
2. Linux: read `~/.config/autostart/*.desktop` and `/etc/xdg/autostart/*.desktop`, parse `Name`, `Exec`, `Icon`, and `Hidden`/`X-GNOME-Autostart-enabled`. Enable and disable by writing an override `.desktop` file in the user directory with `Hidden=true` or `Hidden=false`.
3. macOS: read `~/Library/LaunchAgents/*.plist` and `/Library/LaunchAgents/*.plist` with `plist` parsing kept to a small local parser or a new `plist` dependency. Report entries read-only when enable/disable is not permitted; do not edit system plists.
4. Keep the shared filter, sort, and executable-path parsing at module level, and add fixture tests for the `.desktop` parser.
5. Set `startup` to true on both Unix hosts in `platform::capabilities()`.
6. Verify the Windows Startup workspace is unchanged and CI is green.
**Exit criteria:** Windows tests pass; parser tests pass; CI green.
**Commit message:** `feat: add Linux and macOS startup entries`

## Chunk 6: Unix services

**Depends on:** Chunk 1, Chunk 2
**Why:** F3. The Services workspace returns an empty list off Windows.
**Entry criteria:** Chunk 2 complete; CI green.
**Steps:**
1. Split `src/infra/services.rs`'s `platform` module into Windows, Linux, and macOS implementations.
2. Linux: enumerate with `systemctl list-units --type=service --all --plain --no-legend`, start/stop/restart with `systemctl`. Report the capability as false when `systemctl` is absent.
3. macOS: enumerate with `launchctl list`, start/restart with `launchctl kickstart -k`, stop with `launchctl kill SIGTERM`. Return the command error text to the UI on failure.
4. Add fixture tests for both command-output parsers that run on Windows.
5. Set `services` to true on both Unix hosts in `platform::capabilities()`.
6. Verify the Windows Services workspace is unchanged and CI is green.
**Exit criteria:** Windows tests pass; parser tests pass; CI green.
**Commit message:** `feat: add Linux and macOS service control`

## Chunk 7: Documentation and support matrix

**Depends on:** Chunks 2-6
**Why:** F2, F4. The README currently states Windows-only support and gives no Linux build dependencies.
**Entry criteria:** All feature chunks complete; CI green.
**Steps:**
1. Update `README.md` requirements, build instructions, and limitations for macOS and Linux, including the Linux system packages used in CI.
2. Add a platform support table matching the capability matrix in the assessment. Mark deferred features as unavailable on macOS and Linux.
3. Update the data locations section to list all three paths.
4. Mention the CI workflow in the testing section.
**Exit criteria:** Documentation matches the implemented behavior; no stale Windows-only claims remain.
**Commit message:** `docs: document cross-platform support and limitations`

## Post-flight Checks

- [ ] Full test suite passes on Windows
- [ ] CI green on Windows, macOS, and Linux
- [ ] No deferred feature is presented as supported
- [ ] Assessment findings F1-F7 are resolved or explicitly deferred
- [ ] No TODO/FIXME markers left from this refactor

# Refactor Log

## 2026-12-08

- Read the repository and assessed Windows coupling across `src/infra`, `src/pages`, `src/layouts`, and `tests/integration`.
- Ran `cargo test --test integration` on Windows: 32 passed, 0 failed.
- Confirmed `gpu.rs` had no platform gate and blocked non-Windows builds.
- Confirmed six infra modules already had non-Windows stubs.
- Confirmed all integration tests were gated behind `#[cfg(windows)]` and no CI workflow existed.
- Wrote `docs/architecture-assessment.md`, `refactor-plan.md`, and `refactor-manifest.json`.
- Planned 7 chunks. Feature work for GPU engines, thermals, and the memory optimizer on macOS and Linux is deferred pending an owner decision.
- Owner approved the plan. Created branch `refactor/cross-platform`.
- Amended the plan before execution: Unix capabilities start false and flip in the chunk that lands each backend, instead of being set true from the parity matrix up front.
- Finished Chunk 1. The first CI run passed Windows and Ubuntu; the macOS job was cancelled by the runner queue after 15 minutes without starting. Re-ran the failed job and it passed in 5m30s. Run 47917622943 is green on all three hosts. Windows tests: 32 passed.
- Started Chunk 2: capability-driven interface.
- Finished Chunk 2. Windows tests 32/32 and CI run 47924916142 green on all three hosts. Unsupported workspaces, channels, and the Memory section are gated; shortcuts use the platform modifier.
- Started Chunk 3: Unix process control.
- Finished Chunk 3. Windows integration 32/32, unit 2/2; CI run 47926328793 green on all three hosts. Process priority, signals, and Linux affinity now work off Windows; trim and efficiency mode stay unsupported.
- Started Chunk 4: Unix network ports.
- Finished Chunk 4. Windows integration 32/32, unit 7/7; CI run 47927879895 green on all three hosts. Ports now enumerate from /proc on Linux and lsof on macOS; parsers have fixture tests.
- Started Chunk 5: Unix startup entries.
- Finished Chunk 5. Windows integration 32/32, unit 12/12; CI run 47929164599 green on all three hosts. Linux reads XDG autostart files with write-through user overrides; macOS reads launch agents read-only.
- Started Chunk 6: Unix services.
- Finished Chunk 6. Windows integration 32/32, unit 14/14; CI run 47930662511 green on all three hosts. Linux drives systemd and hides the workspace when systemctl is absent; macOS drives launchd jobs.
- Started Chunk 7: documentation and support matrix.
- Finished Chunk 7. README now covers Windows, macOS, and Linux with a support matrix, Linux build packages, three data locations, and the CI workflow. Replaced the last Windows-only UI strings in the process inspector, ports, startup, and host fallback.
- Post-flight: Windows integration 32/32 and unit 14/14; CI run 47931545068 green on all three hosts; no deferred feature is presented as supported; assessment findings F1-F7 are resolved or listed as deferred in the README; no TODO or FIXME markers were added.

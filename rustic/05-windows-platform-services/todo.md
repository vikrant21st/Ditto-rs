# Phase 5 - Windows platform services

Status: in_progress

Objective: port Windows clipboard, paste, hotkey, tray, lifecycle, window/DPI/focus, power, file, and networking behavior behind testable Rust contracts.

Dependencies: Phase 4's database core is pushed at commit `01871ea`; the final native Windows test gate remains pending.

Exit gate: platform contracts and fixtures pass focused Rust tests; Windows x64/ARM64 integration coverage is present and can run in CI or a Windows host.

- [done] Define the platform service crate and cross-platform-neutral contracts.
- [done] Port clipboard monitoring, format capture, safe open/close, and format payload ownership.
- [done] Port clipboard paste and SendKeys-equivalent parsing and event construction.
- [done] Port hotkeys, accelerators, tray state, and single-instance lifecycle behavior.
- [done] Port power resume, file, external-window, DPI, and focus integration behavior.
- [done] Port networking, friend discovery, and file transfer frame contracts.
- [done] Add Windows FFI adapters and Windows-gated integration tests.
- [done] Run and pass Windows x64 platform integration tests locally.
- [done] Cross-build Windows ARM64 platform and workspace targets locally.
- [blocked] Execute ARM64 Windows integration binaries; no ARM64 Windows host is available locally.
- [done] Run focused crate tests, workspace tests, lint, format, and diff checks; record Windows-target limitations.

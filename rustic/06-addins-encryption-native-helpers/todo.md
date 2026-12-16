# Phase 6 - Add-ins, encryption, and native helper projects

Status: in_progress

Objective: preserve the DittoUtil add-in contracts, add portable Rust equivalents for its data transformations, retain the legacy encrypted-data wire format, and document native helper ABI/lifecycle requirements with compatibility tests.

Dependencies: Rust workspace and domain contracts exist. Phases 2-5 remain open; this phase does not close or depend on their outstanding native Windows gates.

Exit gate: Rust add-in contracts and encryption round-trip/compatibility tests pass; native add-in and helper DLL lifecycle contracts have Windows x64/ARM64 integration coverage before this phase can be complete.

- [done] Inspect legacy add-in exports, clipboard transformation behavior, encryption header/derivation, and helper DLL exports and lifecycle.
- [done] Add portable add-in contracts and port the data-only text, image-link, and clipboard transformations with focused fixtures.
- [done] Implement the legacy encrypted-data format in Rust with OS-backed randomness, strict input validation, and round-trip/tamper tests.
- [done] Record exact native ABI requirements for DittoUtil, ICU Loader, focus DLL, and FocusHighlight helper; add compatible Rust boundary contracts where host-independent.
- [blocked] Add captured third-party add-in/helper DLL fixtures and execute native helper lifecycle tests; no such fixtures or Windows x64/ARM64 host are available.
- [done] Run focused and workspace validation and update this phase analysis.
- [blocked] Close the phase exit gate after captured native compatibility fixtures and Windows x64/ARM64 add-in/helper integration tests pass. Blocked by unavailable third-party DLL/helper fixtures and the lack of a Windows integration host/runner.

# Phase 7 analysis

## Confirmed findings

- The legacy UI is MFC/Win32 with the main frame, property-sheet options, quick-paste window, tray window, edit frame, dialogs, resource `.rc` content, themes, localization, and DPI code.
- `CP_Main.rc` contains the menus, accelerators, dialogs, list/toolbar-style controls, and resources for the legacy application.
- The Rust platform crate already provides clipboard, SendKeys, hotkey, tray, focus, DPI, and lifecycle-neutral contracts that the UI boundary can consume.
- The working tree contains unrelated existing edits and must be preserved.

## Decisions and constraints

- Confirmed: direct Win32 APIs are the compatibility choice for native UI behavior; GPUI is not appropriate unless Win32 is insufficient.
- This implementation phase is host-neutral and excludes CI, ARM64 execution, and native legacy binding work as explicitly requested.
- Native MFC smoke tests and visual/DPI execution require a Windows desktop host and are not claimed complete from host-neutral tests.
- `ditto-ui` provides the Rust view-state boundary for main clip navigation, quick-paste selection, editing dirty state, dialog/tray/notification identities, keyboard accelerators, theme/localization resources, and DPI scaling.

## Phase implementation

- Added the `ditto-ui` workspace crate and registered it as a default workspace member.
- Added typed legacy surface inventory: main list, search, groups, details, editing, import/export, options, quick paste, tray, notifications, about, and friends.
- Added deterministic clip-list and quick-paste selection behavior with clamped navigation.
- Added host-neutral keyboard mappings for search, import, export, paste, close, delete, and new-clips actions.
- Added editing, dialog, notification, tray, theme/resource, and DPI contract types.

## Validation notes

- `cargo fmt --all` passed.
- `cargo test -p ditto-ui --locked` passed with 7 UI contract tests.
- `cargo test --workspace --locked` passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` passed.
- `git diff --check` passed.
- Native Windows UI smoke tests, real MFC/Win32 rendering, visual theme/DPI checks, and keyboard/paste workflows remain blocked by the absence of an interactive Windows desktop UI host. CI and ARM64-dependent execution were excluded by the request.

## Assumptions

- A Rust UI crate can own deterministic view state and keyboard/workflow transitions while a later adapter binds it to Win32.
- Inventory completeness is defined as named legacy surfaces and mapped contract types, not pixel-perfect recreation.

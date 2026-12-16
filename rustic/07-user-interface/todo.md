# Phase 7 - User interface

Status: in_progress

Objective: define a host-neutral Rust UI boundary and inventory/port the Ditto MFC workflows needed for main, quick-paste, tray, editing, options, and notification surfaces.

Dependencies: core and platform Rust contracts exist. CI, legacy, and ARM64-dependent work is excluded from this phase.

Exit gate: documented UI inventories and keyboard/view-state contracts pass focused Rust tests; native Windows UI smoke coverage remains blocked until a Windows UI host is available.

- [done] Inventory MFC dialogs, windows, controls, resources, themes, languages, and keyboard flows.
- [done] Define the Rust UI boundary and choose direct Win32 as the compatibility host.
- [done] Port main clip-list, search, group, details/editing, import/export, and options state transitions.
- [done] Port quick-paste, tray, editing-window, dialogs, and notification state transitions.
- [done] Port localization, theme, icon/resource, menu/toolbar, and DPI-neutral contracts.
- [done] Add host-neutral UI workflow and keyboard tests, then run the smallest Rust validation set.
- [blocked] Execute native Windows UI smoke tests and key workflows; no Windows desktop UI host/runner is available for this session.

# Migration component contracts

## C1 - Pure domain

Owner: migration implementation lead.

Scope: deterministic text, regex, CRC, hashing, slug, conversions, clipboard format models, aggregators, import/export, search, filtering, grouping, sorting, clip comparison, scripts, and add-in value types.

Parity criterion: same output and ordering for identical fixtures; no format or behavior regression in the shared contract suite.

Phase mapping: Phase 3.

## C2 - Database core

Owner: migration implementation lead.

Scope: SQLite open/create/upgrade, schema/index/trigger compatibility, transactions, backup/restore, clips/groups/duplicate detection/statistics, preferences/lifecycle state.

Parity criterion: every supplied legacy database remains readable or upgradeable without data loss or destructive conversion.

Phase mapping: Phase 4.

## C3 - Windows platform services

Owner: Windows platform owner.

Scope: clipboard monitoring/paste, SendKeys behavior, hotkeys, tray, single instance, power/file/window/DPI/focus integration, networking and friend discovery.

Parity criterion: state and side effects match the legacy contract on Windows x64 and ARM64.

Phase mapping: Phase 5.

## C4 - Add-in ABI

Owner: add-in compatibility owner.

Scope: `DittoAddin`, `SupportedFunctions`, pre-paste exports, `CDittoInfo`, `CDittoAddinInfo`, `CFunction`, `IClip`, and third-party ABI/version validation.

Parity criterion: legacy add-ins load and receive equivalent structure values/side effects.

Phase mapping: Phase 6.

## C5 - Native helpers

Owner: native platform owner.

Scope: EncryptDecrypt behavior, ICU loader, focus DLL/helper lifecycle, error recovery, and loader contracts.

Parity criterion: encrypted data round-trips and helper loading/failure behavior remain compatible.

Phase mapping: Phase 6.

## C6 - UI boundary

Owner: UI owner.

Scope: MFC dialogs/windows/menus/resources, themes/localization, main list, quick paste, tray, editing/options, keyboard flows, DPI behavior.

Parity criterion: documented workflows match legacy behavior and pass Windows UI smoke tests.

Phase mapping: Phase 7.

## C7 - Packaging and distribution

Owner: release owner.

Scope: Inno Setup, portable ZIP, AppX, Chocolatey, GitHub release, code signing, upgrade/rollback locations.

Parity criterion: signed or approved x64/ARM64 artifacts install, upgrade, uninstall, and preserve user data.

Phase mapping: Phase 8.

## C8 - Cutover

Owner: migration release lead.

Scope: end-to-end parity, soak testing, recovery, final data compatibility, legacy binding removal, one-cycle rollback.

Parity criterion: Rust becomes the default supported implementation only after all prior gates pass.

Phase mapping: Phase 9.

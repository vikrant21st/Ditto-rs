# Phase 1 migration inventory

## Solution and projects

| Component | Evidence | Platform/output | Migration boundary |
|---|---|---|---|
| CP_Main | [CP_Main_10.sln](/workspaces/Ditto-rs/CP_Main_10.sln), [CP_Main.vcxproj](/workspaces/Ditto-rs/CP_Main.vcxproj) | MFC x86/x64/ARM64 application, `Ditto.exe` | Core application, UI, data, platform services |
| DittoUtil | [Addins/DittoUtil/](/workspaces/Ditto-rs/Addins/DittoUtil) | Pre-paste add-in DLL | Add-in ABI and compatibility |
| EncryptDecrypt | [EncryptDecrypt/](/workspaces/Ditto-rs/EncryptDecrypt) | Static library linked by the app | Stored/network encryption compatibility |
| focus | [focusdll/](/workspaces/Ditto-rs/focusdll) | Focus integration DLL | External-window/focus helper |
| FocusHighlight | [FocusHighlight/](/workspaces/Ditto-rs/FocusHighlight) | Focus-highlight helper project | Visual focus helper lifecycle |
| ICU_Loader | [ICU_Loader/](/workspaces/Ditto-rs/ICU_Loader) | `ICU_Loader.dll` | ICU loading/Unicode helper |
| U3Stop | [U3Stop/](/workspaces/Ditto-rs/U3Stop) | Legacy helper executable project | Exclusion candidate; confirm distribution impact in Phase 2 |

## Runtime data and dependencies

- Normal AppData: `%APPDATA%\Ditto\`
- Windows Store: `%LOCALAPPDATA%\Ditto_WindowsApp\`
- Chocolatey: `%LOCALAPPDATA%\Ditto_ChocolateyApp\`
- Portable: executable directory, selected by the presence of a local `portable` marker or local `Ditto.Settings`
- Database: `Ditto.db` unless overridden in settings, with alternate database selection and numbered fallback databases
- Legacy paths: `Ditto.db`, `Ditto.Settings`, `Ditto.Settings` in AppData/executable directory, and registry fallback under `HKCU\Software\Ditto`
- Resources: MFC `.rc`, icons/bitmaps/PNGs/cursors in [res/](/workspaces/Ditto-rs/res), language XML files, theme XML files
- Bundled libraries: SQLite amalgamation with extensions, zlib, LZ4, TinyXML, ChaiScript, QRCode, and Win32/MFC dependencies

## Runtime map

- Main app: captures clipboard formats, monitors clipboard, maintains clips/groups/search, pastes, and hosts the MFC UI.
- Database: opens/creates SQLite databases, performs migrations/index creation, backup/restore, import/export, and trigger-based cleanup.
- Add-ins: loads [DittoUtil](/workspaces/Ditto-rs/Addins/DittoUtil) exports and passes `CDittoInfo`/`IClip` data.
- Encryption: `EncryptDecrypt` and receive/send paths protect network payload behavior and may protect stored fields; exact algorithms remain a fixture-driven contract in Phase 6.
- ICU loader: resolves native ICU integration.
- Focus helper: tracks focus/paste targets and highlights where needed.
- Setup: x64/ARM64 Inno Setup installers, portable ZIP, Windows Store/AppX, Chocolatey packages.
- Release: GitHub Actions builds, SignPath signing, Chocolatey publishing, AppX packaging, and GitHub publication.

## Project inventory notes

Evidence for resource/build outputs is in [CP_Main.rc](/workspaces/Ditto-rs/CP_Main.rc), [CP_Main.vcxproj](/workspaces/Ditto-rs/CP_Main.vcxproj), [DittoSetup/](/workspaces/Ditto-rs/DittoSetup), and [.github/workflows/](/workspaces/Ditto-rs/.github/workflows).

# Phase 1 analysis

## Confirmed findings

- Repository state at start: clean `rustic` branch with no uncommitted changes.
- The root Visual Studio solution is [CP_Main_10.sln](/workspaces/Ditto-rs/CP_Main_10.sln). It contains the main MFC application, `DittoUtil`, `EncryptDecrypt`, `focus`, `FocusHighlight`, and `ICU_Loader` projects.
- The main application is [CP_Main.vcxproj](/workspaces/Ditto-rs/CP_Main.vcxproj). It targets Win32, x64, and ARM64 and uses MFC, Unicode, C++17, Windows SDK 10.0, and MFC dynamic linking.
- Runtime source is concentrated under [src/](/workspaces/Ditto-rs/src), with shared interfaces under [Shared/](/workspaces/Ditto-rs/Shared).
- The SQLite implementation is bundled under [src/sqlite/](/workspaces/Ditto-rs/src/sqlite). Database access is through `CppSQLite3`.
- `Ditto.db` is created under `%APPDATA%\Ditto` for normal installs, `%LOCALAPPDATA%\Ditto_WindowsApp` for the Store layout, or `%LOCALAPPDATA%\Ditto_ChocolateyApp` for Chocolatey. Portable mode uses the executable directory and local `Ditto.Settings`.
- [src/Options.cpp](/workspaces/Ditto-rs/src/Options.cpp) supports an executable-local INI named `Ditto.Settings`, an AppData INI in the same distribution-specific location, and legacy registry conversion.
- [src/DatabaseUtilities.cpp](/workspaces/Ditto-rs/src/DatabaseUtilities.cpp) defines `Main`, `Data`, `Types`, `CopyBuffers`, and `MainDeletes`; it also defines deletion triggers and schema upgrade/index logic.
- Exported `.dto` files use a versioned SQLite format: `Main(lID, lVersion, mText)`, `Data(lID, lParentID, strClipBoardFormat, lOriginalSize, ooData)`, with blob payloads stored with zlib compression.
- [src/Theme.cpp](/workspaces/Ditto-rs/src/Theme.cpp) loads theme XML from `Themes/*.xml` with root `Ditto_Theme_File`.
- [src/MultiLanguage.cpp](/workspaces/Ditto-rs/src/MultiLanguage.cpp) loads localized UI maps and resources; installer content includes `Language/*.xml`.
- [Addins/DittoUtil/Exports.cpp](/workspaces/Ditto-rs/Addins/DittoUtil/Exports.cpp) exposes named pre-paste add-in functions and [Shared/IAddinExports.h](/workspaces/Ditto-rs/Shared/IAddinExports.h) declares the ABI/export contract.
- [DittoSetup/DittoSetup_10.iss](/workspaces/Ditto-rs/DittoSetup/DittoSetup_10.iss) is the x64 installer and publishes HKCU startup/settings/file-association entries plus HKLM crash-dump configuration.
- [DittoSetup/DittoSetup_arm64.iss](/workspaces/Ditto-rs/DittoSetup/DittoSetup_arm64.iss) packages ARM64.
- [.github/workflows/build.yml](/workspaces/Ditto-rs/.github/workflows/build.yml) builds x64, signs binaries/installer, builds portable/AppX/Chocolatey outputs, and publishes GitHub releases.
- [ReadMe.md](/workspaces/Ditto-rs/ReadMe.md) confirms local-first behavior: no login, cloud, or telemetry.

## Assumptions

- No database or migration fixtures are present in the repository; a fixture extraction step will be required in later phases.
- Owner names are not recorded in repository metadata; owners are assigned operationally as “Migration lead” until the project explicitly names maintainers.

## Validation notes

- Validation is documentation/inventory-only for this phase. Commands used: `git status --short --branch`, repository globbing, targeted source/config view, and ripgrep searches.
- A repository-wide Rust baseline check was also run with `cargo test --workspace`; it passed 66 unit/integration tests with 0 failures.
- No build or test failure required a code fix because no Phase 1 executable behavior or Rust code was introduced and the baseline suite is currently green.
- Exit-gate review: confirmed inventory exists, runtime/release paths are mapped, persistence formats are documented, C1-C8 later-phase contracts are named, and fixture acquisition scenarios are recorded.

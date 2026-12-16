# Phase 8 - Packaging, signing, and distribution

Status: in_progress

Objective: establish an x64 Rust release/portable layout and compatibility contracts without changing CI, ARM64 packaging, legacy publication paths, or Chocolatey/AppX distribution.

Dependencies: Phase 7 UI host-neutral contracts exist, but the Rust application executable and native Windows smoke gate are not complete.

Exit gate: x64 Rust release artifacts and installer/portable packages install and uninstall cleanly; ARM64, CI, legacy publication, and third-party stores are excluded.

- [done] Inventory existing x64 installer, portable, signing, and GitHub release layout.
- [done] Define a host-neutral Rust x64 release-layout and upgrade-preservation contract.
- [done] Add focused release-layout and upgrade-preservation tests.
- [done] Add a portable x64 Rust artifact staging script that preserves Language, Themes, and Addins.
- [blocked] Replace the x64 installer source because no Rust Ditto.exe exists in the repository or workspace yet.
- [blocked] Execute signed or approved x64 installer and portable install/uninstall validation; no Windows desktop/signing host is available.
- [blocked] Preserve and validate code signing and GitHub release publication in Rust release automation; excluded CI and signing credentials unavailable.
- [done] Document x64 package boundaries and explicitly exclude ARM64, CI, legacy, Chocolatey, and AppX work.

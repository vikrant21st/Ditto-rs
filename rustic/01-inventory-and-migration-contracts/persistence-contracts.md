# Persistence and format contracts

## Database contract

Confirmed primary tables and schema source: [src/DatabaseUtilities.cpp](/workspaces/Ditto-rs/src/DatabaseUtilities.cpp).

### Main

`lID`, `lDate`, `mText`, `lShortCut`, `lDontAutoDelete`, `CRC`, `bIsGroup`, `lParentID`, `QuickPasteText`, `clipOrder`, `clipGroupOrder`, `globalShortCut`, `lastPasteDate`, `stickyClipOrder`, `stickyClipGroupOrder`, `MoveToGroupShortCut`, `GlobalMoveToGroupShortCut`.

This table stores clips, groups, ordering, shortcuts, sticky state, paste metadata, and duplicate comparison data.

### Data

`lID`, `lParentID`, `strClipBoardFormat`, `ooData`.

This table stores the format name and binary payload for each clipboard format. Format lookup and ordering must remain compatible.

### Supporting tables

- `Types`: `lID`, `TypeText`
- `CopyBuffers`: `lID`, `lClipID`, `lCopyBuffer`
- `MainDeletes`: `clipID`, `modifiedDate`

Deletion triggers create tombstones and remove corresponding `Data` and `CopyBuffers` rows.

## Database behavior criteria

- Keep existing database contents and stored formats; no automatic destructive conversion.
- Preserve database location fallback and portable detection.
- Preserve `.ddd`/backup/gzip validation and restore behavior.
- Preserve upgrade behavior, including additive `ALTER TABLE` migrations and existing index semantics.
- Rename unrecognized databases without silently deleting contents.
- Compare corrupt-database, network-share, read-only, upgrade, backup, restore, rollback, and concurrent-open behavior through fixtures.

## Preferences and registry

- [src/Options.cpp](/workspaces/Ditto-rs/src/Options.cpp) stores settings in Unicode `Ditto.Settings` INI files or converts from registry values.
- Normal settings live with AppData or executable-local data according to distribution mode.
- Registry keys and values confirmed for installer behavior include:
  - `HKCU\Software\Ditto`
  - `HKCU\Software\Ditto\PasteStrings`
  - `HKCU\Software\Ditto\CopyStrings`
  - startup key under `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run`
  - `.dto` file association under `HKCR`
  - crash dumps under `HKLM\Software\Microsoft\Windows\Windows Error Reporting\LocalDumps\Ditto.exe`

## Theme and language XML

- Themes use `Ditto_Theme_File` XML documents and preserve defaults for omitted values.
- Languages use XML maps for menus, dialogs, strings, hotkeys, and delete prompts.
- Installed themes/languages are shipped resources, not migration-format sources.

## Clipboard format contract

- Clipboard formats include standard Win32 formats and custom formats registered by applications.
- Core aggregators exist for text, Unicode text, HTML, RTF, image/DIB, and file-drop formats.
- Format names and exact binary payload bytes must be preserved.
- Paste behavior must preserve format selection and file/text aggregation semantics.
- Contract fixtures must include:
  - CF_TEXT
  - CF_UNICODETEXT
  - CF_DIB
  - CF_HDROP
  - registered HTML/Rich Text formats
  - at least one unknown/custom registered format

## Import/export contract

Confirmed `.dto` export/import implementation: [src/Clip_ImportExport.cpp](/workspaces/Ditto-rs/src/Clip_ImportExport.cpp).

- Export format version 1
- Main rows contain one description and format metadata
- Data rows contain format name, original size, and zlib-compressed blob
- Import must support database-add and clipboard-place modes
- Multiple imported text clips append text and Unicode text values when placed together

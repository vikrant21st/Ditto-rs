use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use ditto_data_formats::ClipboardPayload;
use ditto_legacy_oracle::{execute_fixture, main_row_count};

struct TemporaryDatabase(PathBuf);

impl TemporaryDatabase {
    fn new() -> Self {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ditto-legacy-oracle-{}-{unique_id}.db",
            std::process::id()
        ));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("create temporary database file");
        Self(path)
    }
}

impl Drop for TemporaryDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn legacy_sqlite_reads_synthetic_database_fixture() {
    let database = TemporaryDatabase::new();
    let sql = include_str!("../fixtures/database.sql");

    execute_fixture(&database.0, sql).expect("execute legacy SQLite fixture");

    assert_eq!(main_row_count(&database.0).expect("read Main row count"), 2);
}

#[test]
fn preference_fixture_is_sanitized_and_available_to_adapters() {
    let fixture = include_str!("../fixtures/preferences.ini");

    assert!(fixture.contains("; Synthetic fixture"));
    assert!(fixture.contains("[Ditto]"));
    assert!(fixture.contains("AdjustClipsForCRC=1"));
}

#[test]
fn theme_fixture_uses_the_legacy_root_element() {
    let fixture = include_str!("../fixtures/theme.xml");

    assert!(fixture.contains("<Ditto_Theme_File>"));
    assert!(fixture.contains("</Ditto_Theme_File>"));
}

#[test]
fn clipboard_fixture_preserves_utf8_payload_bytes() {
    let fixture = include_bytes!("../fixtures/clipboard-text.txt");

    assert_eq!(fixture, b"Sanitized clipboard fixture\n");
}

#[test]
fn clipboard_fixture_adapter_preserves_unicode_format_bytes() {
    let hex = include_str!("../fixtures/clipboard-unicode.hex").trim();
    let hex = hex.as_bytes();
    assert_eq!(hex.len() % 2, 0, "fixture hex must contain complete bytes");
    let data = hex
        .chunks(2)
        .map(|pair| {
            let digits = std::str::from_utf8(pair).expect("fixture contains ASCII hex");
            u8::from_str_radix(digits, 16).expect("fixture contains valid hexadecimal bytes")
        })
        .collect();
    let payload = ClipboardPayload {
        format_name: "CF_UNICODETEXT".to_owned(),
        data,
    };

    assert_eq!(payload.format_name, "CF_UNICODETEXT");
    assert_eq!(payload.data, b"S\0a\0m\0p\0l\0e\0\0\0");
}

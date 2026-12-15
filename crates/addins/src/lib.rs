use std::fmt;
use std::io;

pub const CF_TEXT: u32 = 1;
pub const CF_UNICODETEXT: u32 = 13;
pub const HTML_FORMAT_NAME: &str = "HTML Format";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddinFunctionType {
    PrePaste,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AddinFunction {
    pub name: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AddinMetadata {
    pub name: String,
    pub version: u32,
    pub private_version: u32,
}

pub fn supported_functions(function_type: AddinFunctionType) -> [AddinFunction; 4] {
    match function_type {
        AddinFunctionType::PrePaste => [
            AddinFunction {
                name: "PasteAnyAsText",
                display_name: "Paste Any Clip As Text",
                description:
                    "Displays a list of clip formats allowing you to select one and paste the contents as text",
            },
            AddinFunction {
                name: "ConvertPathToHtmlImageTag",
                display_name: "Paste As html image link",
                description: "Converts a CF_DIB or CF_HDROP to a html format for pasting into outlook express",
            },
            AddinFunction {
                name: "ClearReadOnlyFlag",
                display_name: "Clear read only flag",
                description: "Clears read only flag on the types CF_HDROP, or files paths in text",
            },
            AddinFunction {
                name: "SetReadOnlyFlag",
                display_name: "Set read only flag",
                description: "Sets read only flag on the types CF_HDROP, or files paths in text",
            },
        ],
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AddinError {
    MissingTerminator,
    OddUtf16ByteLength,
    InvalidUtf16,
    InvalidDib,
    DibTooLarge,
}

impl fmt::Display for AddinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTerminator => write!(f, "clipboard text is missing its terminator"),
            Self::OddUtf16ByteLength => write!(f, "UTF-16 clipboard data has an odd byte length"),
            Self::InvalidUtf16 => write!(f, "clipboard data contains invalid UTF-16"),
            Self::InvalidDib => write!(f, "CF_DIB data has an invalid bitmap header"),
            Self::DibTooLarge => write!(f, "CF_DIB data is too large for a BMP file"),
        }
    }
}

impl std::error::Error for AddinError {}

pub fn ditto_util_metadata() -> AddinMetadata {
    AddinMetadata {
        name: "Ditto Utils".to_owned(),
        version: 1,
        private_version: 1,
    }
}

pub fn paste_as_text(payload: &[u8], paste_as_unicode: bool) -> TextPayload {
    let mut result = payload.to_vec();
    let output_format = if paste_as_unicode {
        for unit in result.as_chunks_mut::<2>().0 {
            if *unit == [0, 0] {
                unit.copy_from_slice(&[b' ', 0]);
            }
        }
        CF_UNICODETEXT
    } else {
        result.iter_mut().for_each(|byte| {
            if *byte == 0 {
                *byte = b' ';
            }
        });
        CF_TEXT
    };

    TextPayload {
        format: output_format,
        bytes: result,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextPayload {
    pub format: u32,
    pub bytes: Vec<u8>,
}

pub fn remove_line_feeds(
    format: u32,
    rich_text_format: Option<u32>,
    data: &mut [u8],
) -> Result<bool, AddinError> {
    match format {
        CF_TEXT => {
            let end = data
                .iter()
                .position(|byte| *byte == 0)
                .ok_or(AddinError::MissingTerminator)?;
            let transformed = replace_bytes(&data[..end], b"\r\n", b" ");
            data[..transformed.len()].copy_from_slice(&transformed);
            data[transformed.len()] = 0;
            Ok(true)
        }
        CF_UNICODETEXT => {
            if !data.len().is_multiple_of(2) {
                return Err(AddinError::OddUtf16ByteLength);
            }
            let end = data
                .as_chunks::<2>()
                .0
                .iter()
                .position(|unit| *unit == [0, 0])
                .ok_or(AddinError::MissingTerminator)?;
            let mut transformed = Vec::with_capacity(end * 2);
            let mut units = data[..end * 2].as_chunks::<2>().0.iter().peekable();
            while let Some(unit) = units.next() {
                if *unit == [b'\r', 0] && units.peek().is_some_and(|next| **next == [b'\n', 0]) {
                    units.next();
                    transformed.extend_from_slice(&[b' ', 0]);
                } else {
                    transformed.extend_from_slice(unit);
                }
            }
            data[..transformed.len()].copy_from_slice(&transformed);
            data[transformed.len()..transformed.len() + 2].fill(0);
            Ok(true)
        }
        _ if Some(format) == rich_text_format => {
            let end = data
                .iter()
                .position(|byte| *byte == 0)
                .ok_or(AddinError::MissingTerminator)?;
            let mut transformed = replace_bytes(&data[..end], b"\\par\r\n", b" ");
            transformed = replace_bytes(&transformed, b"\\par ", b" ");
            transformed = replace_bytes(&transformed, b"\\line ", b" ");
            data[..transformed.len()].copy_from_slice(&transformed);
            data[transformed.len()] = 0;
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub fn utf8_to_utf16le(input: &str) -> Vec<u8> {
    input.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub fn utf16le_to_string(input: &[u8]) -> Result<String, AddinError> {
    if !input.len().is_multiple_of(2) {
        return Err(AddinError::OddUtf16ByteLength);
    }
    let units = input
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
    String::from_utf16(&units.collect::<Vec<_>>()).map_err(|_| AddinError::InvalidUtf16)
}

pub fn image_paths_to_html(paths: &[impl AsRef<str>]) -> String {
    let mut output = String::new();
    for (index, path) in paths.iter().enumerate() {
        let path = path.as_ref();
        let lower = path.to_ascii_lowercase();
        if ![
            ".bmp", ".dib", ".jpg", ".jpeg", ".jpe", ".jfif", ".gif", ".tif", ".tiff", ".png",
        ]
        .iter()
        .any(|extension| lower.contains(extension))
        {
            continue;
        }

        output.push_str("<IMG src=\"file:///");
        output.push_str(&escape_html_attribute(path));
        output.push_str("\">");
        if index + 1 < paths.len() {
            output.push_str("<br>");
        }
    }
    output
}

pub fn dib_to_bmp(dib: &[u8]) -> Result<Vec<u8>, AddinError> {
    if dib.len() < 40 {
        return Err(AddinError::InvalidDib);
    }
    let header_size = u32::from_le_bytes(dib[..4].try_into().unwrap()) as usize;
    if header_size < 40 || header_size > dib.len() {
        return Err(AddinError::InvalidDib);
    }

    let bit_count = u16::from_le_bytes(dib[14..16].try_into().unwrap());
    let colors_used = u32::from_le_bytes(dib[32..36].try_into().unwrap());
    let palette_entries = if bit_count > 8 {
        0
    } else if colors_used != 0 {
        colors_used
    } else {
        1u32 << bit_count
    };
    let size = u32::try_from(dib.len()).map_err(|_| AddinError::DibTooLarge)?;
    let file_size = size.checked_add(14).ok_or(AddinError::DibTooLarge)?;
    let bits_offset = 14u32
        .checked_add(40)
        .and_then(|offset| offset.checked_add(palette_entries.checked_mul(4)?))
        .ok_or(AddinError::DibTooLarge)?;

    let mut bmp = Vec::with_capacity(dib.len() + 14);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&bits_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Ok(bmp)
}

pub fn read_only_file_paths(
    dropped_paths: Option<&[String]>,
    unicode_text: Option<&str>,
    ansi_text_as_unicode: Option<&str>,
) -> Vec<String> {
    let candidates: Vec<String> = dropped_paths
        .filter(|paths| !paths.is_empty())
        .map(|paths| paths.to_vec())
        .or_else(|| unicode_text.map(split_legacy_file_lines))
        .filter(|paths| !paths.is_empty())
        .or_else(|| ansi_text_as_unicode.map(split_legacy_file_lines))
        .unwrap_or_default();

    candidates
        .into_iter()
        .map(|path| normalize_legacy_file_path(&path))
        .collect()
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "SetFileAttributesW"]
    fn set_file_attributes_w(file_name: *const u16, attributes: u32) -> i32;
}

#[cfg(windows)]
pub fn apply_read_only(paths: &[impl AsRef<std::path::Path>], read_only: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    const FILE_ATTRIBUTE_READONLY: u32 = 0x1;

    for path in paths {
        let wide_path = path
            .as_ref()
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        if wide_path[..wide_path.len() - 1].contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Windows paths cannot contain NUL characters",
            ));
        }
        let attributes = if read_only {
            FILE_ATTRIBUTE_READONLY
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
        // SAFETY: the path is NUL-terminated and remains alive for the call.
        if unsafe { set_file_attributes_w(wide_path.as_ptr(), attributes) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply_read_only(_paths: &[impl AsRef<std::path::Path>], _read_only: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows file attributes are unavailable on this host",
    ))
}

fn split_legacy_file_lines(text: &str) -> Vec<String> {
    text.split(['\r', '\n'])
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn normalize_legacy_file_path(input: &str) -> String {
    let path = input.trim_matches(' ').to_lowercase();
    if let Some(position) = path.find("//").or_else(|| path.find("\\\\")) {
        return path[position..].to_owned();
    }
    for drive in b'a'..=b'z' {
        let letter = char::from(drive);
        for prefix in [format!("{letter}:\\"), format!("{letter}:/")] {
            if let Some(position) = path.find(&prefix) {
                return path[position..].to_owned();
            }
        }
    }
    path
}

fn escape_html_attribute(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn replace_bytes(input: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(input.len());
    let mut remaining = input;
    while let Some(position) = remaining
        .windows(needle.len())
        .position(|window| window == needle)
    {
        result.extend_from_slice(&remaining[..position]);
        result.extend_from_slice(replacement);
        remaining = &remaining[position + needle.len()..];
    }
    result.extend_from_slice(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::{
        apply_read_only, dib_to_bmp, ditto_util_metadata, image_paths_to_html, paste_as_text,
        read_only_file_paths, remove_line_feeds, supported_functions, utf16le_to_string,
        utf8_to_utf16le, AddinError, AddinFunctionType, CF_TEXT, CF_UNICODETEXT,
    };

    #[test]
    fn paste_as_text_replaces_terminators_in_selected_payload() {
        let ansi = paste_as_text(b"A\0B\0", false);
        assert_eq!(ansi.format, CF_TEXT);
        assert_eq!(ansi.bytes, b"A B ");

        let unicode = paste_as_text(&[b'A', 0, 0, 0, 0, 0], true);
        assert_eq!(unicode.format, CF_UNICODETEXT);
        assert_eq!(unicode.bytes, [b'A', 0, b' ', 0, b' ', 0]);
    }

    #[test]
    fn remove_line_feeds_handles_ansi_utf16_and_rtf_payloads() {
        let mut ansi = b"a\r\nb\0tail".to_vec();
        assert!(remove_line_feeds(CF_TEXT, None, &mut ansi).unwrap());
        assert_eq!(&ansi[..5], b"a b\0\0");

        let mut unicode = "a\r\nb\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(remove_line_feeds(CF_UNICODETEXT, None, &mut unicode).unwrap());
        assert_eq!(utf16le_to_string(&unicode[..6]).unwrap(), "a b");

        let rtf_format = 0xC001;
        let mut rtf = b"{\\rtf1 a\\par\r\nb\\par c\\line d\0".to_vec();
        assert!(remove_line_feeds(rtf_format, Some(rtf_format), &mut rtf).unwrap());
        assert_eq!(
            &rtf[..rtf.iter().position(|byte| *byte == 0).unwrap()],
            b"{\\rtf1 a b c d"
        );
    }

    #[test]
    fn text_conversion_round_trips_non_bmp_characters_and_rejects_bad_utf16() {
        let encoded = utf8_to_utf16le("Ditto 🦀");
        assert_eq!(utf16le_to_string(&encoded).unwrap(), "Ditto 🦀");
        assert_eq!(
            utf16le_to_string(&[0x00]),
            Err(AddinError::OddUtf16ByteLength)
        );
        assert_eq!(
            utf16le_to_string(&[0x00, 0xD8]),
            Err(AddinError::InvalidUtf16)
        );
    }

    #[test]
    fn image_paths_become_escaped_html_and_non_images_are_skipped() {
        assert_eq!(
            image_paths_to_html(&[r#"C:\a"b.png"#, r"C:\notes.txt"]),
            r#"<IMG src="file:///C:\a&quot;b.png"><br>"#
        );
        assert_eq!(
            image_paths_to_html(&[r"C:\a.png", r"C:\b.gif", r"C:\c.txt"]),
            r#"<IMG src="file:///C:\a.png"><br><IMG src="file:///C:\b.gif"><br>"#
        );
    }

    #[test]
    fn dib_payload_is_wrapped_with_a_legacy_bitmap_file_header() {
        let mut dib = vec![0; 44];
        dib[..4].copy_from_slice(&40u32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        let bmp = dib_to_bmp(&dib).unwrap();
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()), 58);
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
        assert_eq!(&bmp[14..], dib);
        assert_eq!(dib_to_bmp(&[0; 12]), Err(AddinError::InvalidDib));
    }

    #[test]
    fn read_only_path_extraction_obeys_drop_then_unicode_then_ansi_priority() {
        let dropped = vec![r"C:\Folder\FILE.TXT".to_owned()];
        assert_eq!(
            read_only_file_paths(
                Some(&dropped),
                Some("D:\\ignored.txt"),
                Some("E:\\ignored.txt")
            ),
            [r"c:\folder\file.txt"]
        );
        assert_eq!(
            read_only_file_paths(None, Some("prefix C:\\One.txt\r\n//server/share"), None),
            [r"c:\one.txt", "//server/share"]
        );
        assert_eq!(
            read_only_file_paths(None, None, Some("relative.txt")),
            ["relative.txt"]
        );
    }

    #[test]
    fn read_only_attribute_updates_fail_explicitly_off_windows() {
        #[cfg(not(windows))]
        assert_eq!(
            apply_read_only(&[std::path::Path::new("unused")], true)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::Unsupported
        );

        #[cfg(windows)]
        {
            let missing = std::env::temp_dir().join(format!(
                "ditto-addin-readonly-missing-{}",
                std::process::id()
            ));
            assert!(apply_read_only(&[missing], true).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn read_only_attribute_can_be_set_and_cleared_on_windows() {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};

        static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ditto-addin-readonly-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(b"test").unwrap();
        drop(file);

        apply_read_only(&[&path], true).unwrap();
        assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
        apply_read_only(&[&path], false).unwrap();
        assert!(!std::fs::metadata(&path).unwrap().permissions().readonly());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn addin_metadata_and_advertised_functions_match_the_legacy_contract() {
        let info = ditto_util_metadata();
        assert_eq!(info.name, "Ditto Utils");
        assert_eq!(info.version, 1);
        assert_eq!(
            supported_functions(AddinFunctionType::PrePaste).map(|function| function.name),
            [
                "PasteAnyAsText",
                "ConvertPathToHtmlImageTag",
                "ClearReadOnlyFlag",
                "SetReadOnlyFlag"
            ]
        );
    }
}

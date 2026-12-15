#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipboardPayload {
    pub format_name: String,
    pub data: Vec<u8>,
}

pub fn crc32_update(state: u32, data: &[u8]) -> u32 {
    let mut crc = state;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

pub fn crc32(data: &[u8]) -> u32 {
    !crc32_update(0xFFFF_FFFF, data)
}

pub fn md5_hex(data: &[u8]) -> String {
    format!("{:x}", md5::compute(data))
}

pub fn normalize_rtf_for_crc(rtf: &[u8]) -> Vec<u8> {
    let mut normalized = rtf.to_vec();
    remove_rtf_section(&mut normalized, b"{\\*\\datastore");
    remove_rtf_parameter(&mut normalized, b"\\rsid", true);
    remove_rtf_parameter(&mut normalized, b"\\insrsid", true);
    remove_rtf_parameter(&mut normalized, b"\\mdispDef1", false);
    normalized
}

fn remove_rtf_parameter(rtf: &mut Vec<u8>, parameter: &[u8], trailing_digits: bool) {
    let mut start = 0;
    while let Some(relative_start) = find_bytes(&rtf[start..], parameter) {
        let parameter_start = start + relative_start;
        if parameter_start > 0 && rtf[parameter_start - 1] == b'\\' {
            start = parameter_start + 1;
            continue;
        }

        let value_start = parameter_start + parameter.len();
        let end = if trailing_digits {
            let Some(length) = rtf[value_start..]
                .iter()
                .position(|byte| !byte.is_ascii_digit())
            else {
                break;
            };
            value_start + length
        } else {
            value_start
        };

        if trailing_digits && end == value_start {
            start = parameter_start + 1;
        } else {
            rtf.drain(parameter_start..end);
            start = parameter_start;
        }
    }
}

fn remove_rtf_section(rtf: &mut Vec<u8>, section: &[u8]) -> bool {
    let Some(start) = find_bytes(rtf, section) else {
        return false;
    };
    let mut nested_depth = 0;
    for (offset, byte) in rtf.iter().enumerate().skip(start + 1) {
        match byte {
            b'{' => nested_depth += 1,
            b'}' if nested_depth == 0 => {
                rtf.drain(start..=offset);
                return true;
            }
            b'}' => nested_depth -= 1,
            _ => {}
        }
    }
    false
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

pub fn aggregate_cf_text(payloads: &[Option<&[u8]>], separator: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    for (index, payload) in payloads.iter().enumerate() {
        let Some(payload) = payload else {
            continue;
        };
        let Some(end) = payload.iter().position(|byte| *byte == 0) else {
            continue;
        };

        result.extend_from_slice(&payload[..end]);
        if index + 1 < payloads.len() {
            result.extend_from_slice(separator);
        }
    }
    result.push(0);
    result
}

pub fn aggregate_cf_unicode_text(payloads: &[Option<&[u8]>], separator: &str) -> Vec<u8> {
    let mut result = Vec::new();
    for (index, payload) in payloads.iter().enumerate() {
        let Some(payload) = payload else {
            continue;
        };
        let mut content = Vec::new();
        let mut terminated = false;
        for pair in payload.as_chunks::<2>().0 {
            let unit = u16::from_le_bytes([pair[0], pair[1]]);
            if unit == 0 {
                terminated = true;
                break;
            }
            content.push(unit);
        }
        if !terminated {
            continue;
        }

        for unit in content {
            result.extend_from_slice(&unit.to_le_bytes());
        }
        if index + 1 < payloads.len() {
            for unit in separator.encode_utf16() {
                result.extend_from_slice(&unit.to_le_bytes());
            }
        }
    }
    result.extend_from_slice(&[0, 0]);
    result
}

pub fn aggregate_hdrop_paths(clips: &[Option<&[String]>], separator: &str) -> String {
    let mut result = String::new();
    for (index, paths) in clips.iter().enumerate() {
        let Some(paths) = paths else {
            continue;
        };
        let mut added_path = false;
        for path in paths.iter().filter(|path| !path.is_empty()) {
            result.push_str(path);
            result.push_str("\r\n");
            added_path = true;
        }
        if added_path && index + 1 < clips.len() {
            result.push_str(separator);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        aggregate_cf_text, aggregate_cf_unicode_text, aggregate_hdrop_paths, crc32, crc32_update,
        md5_hex, normalize_rtf_for_crc,
    };

    #[test]
    fn crc32_matches_the_legacy_clip_convention() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn crc32_can_be_updated_across_format_payloads() {
        let state = crc32_update(0xFFFF_FFFF, b"1234");
        let state = crc32_update(state, b"56789");
        assert_eq!(!state, 0xCBF4_3926);
    }

    #[test]
    fn md5_matches_legacy_lowercase_hex_output() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn rtf_crc_normalization_removes_volatile_sections_and_parameters() {
        let input = br"{\rtf1{\*\datastore hidden}{\rsid123 x}{\insrsid45 y}{\mdispDef1 z}}";
        assert_eq!(normalize_rtf_for_crc(input), br"{\rtf1{ x}{ y}{ z}}");
    }

    #[test]
    fn rtf_crc_normalization_preserves_escaped_parameters_and_unterminated_digits() {
        let input = br"{\rtf1\\rsid123 \rsid456";
        assert_eq!(normalize_rtf_for_crc(input), br"{\rtf1\\rsid123 \rsid456");
    }

    #[test]
    fn cf_text_aggregation_skips_invalid_payloads_and_terminates_output() {
        let payloads = [
            Some(&b"first\0padding"[..]),
            None,
            Some(&b"unterminated"[..]),
        ];
        assert_eq!(aggregate_cf_text(&payloads, b"\r\n"), b"first\r\n\0");
    }

    #[test]
    fn unicode_aggregation_preserves_utf16_and_separator_position() {
        let first = "文"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .chain([0, 0])
            .collect::<Vec<_>>();
        let second = "字"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .chain([0, 0])
            .collect::<Vec<_>>();
        let payloads = [Some(first.as_slice()), Some(second.as_slice())];
        let result = aggregate_cf_unicode_text(&payloads, "\n");
        let expected = "文\n字"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .chain([0, 0])
            .collect::<Vec<_>>();
        assert_eq!(result, expected);
    }

    #[test]
    fn file_drop_text_aggregation_keeps_drop_groups_separate() {
        let first = ["one.txt".to_owned(), "two.txt".to_owned()];
        let empty = [String::new()];
        let second = ["three.txt".to_owned()];
        let clips = [
            Some(first.as_slice()),
            Some(empty.as_slice()),
            Some(second.as_slice()),
        ];

        assert_eq!(
            aggregate_hdrop_paths(&clips, "|"),
            "one.txt\r\ntwo.txt\r\n|three.txt\r\n"
        );
    }
}

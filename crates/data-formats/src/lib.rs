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

pub fn normalize_legacy_text_whitespace(input: &str) -> String {
    input
        .trim_matches(|character: char| {
            character.is_whitespace() || matches!(character, '\t' | '\r' | '\n')
        })
        .to_owned()
}

pub fn normalize_line_endings(input: &str) -> String {
    input
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

pub fn utf8_to_utf16le(input: &str) -> Vec<u8> {
    input.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub fn utf16le_to_string(input: &[u8]) -> Result<String, &'static str> {
    if !input.len().is_multiple_of(2) {
        return Err("UTF-16LE input has an odd byte length");
    }
    let (pairs, _) = input.as_chunks::<2>();
    let units = pairs
        .iter()
        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
        .collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| "UTF-16LE input contains an invalid surrogate pair")
}

fn transliterate(character: char) -> &'static str {
    match character {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'А' => "A",
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'Æ' => "AE",
        'æ' => "ae",
        'Ç' | 'Č' | 'Ć' => "C",
        'ç' | 'č' | 'ć' => "c",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'Ñ' => "N",
        'ñ' => "n",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "O",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
        'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'Ý' | 'Ÿ' => "Y",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        'ą' => "a",
        'Ą' => "A",
        'ę' => "e",
        'Ę' => "E",
        'ł' => "l",
        'Ł' => "L",
        'ń' => "n",
        'Ń' => "N",
        'ś' => "s",
        'Ś' => "S",
        'ź' | 'ż' => "z",
        'Ź' | 'Ż' => "Z",
        'α' | 'а' => "a",
        'β' | 'б' => "b",
        'в' => "v",
        'γ' | 'г' => "g",
        'δ' | 'д' => "d",
        'ε' | 'е' | 'ё' => "e",
        'ζ' | 'з' => "z",
        'η' => "h",
        'θ' => "8",
        'ι' | 'и' => "i",
        'κ' | 'к' => "k",
        'λ' | 'л' => "l",
        'μ' | 'м' => "m",
        'ν' | 'н' => "n",
        'ξ' => "3",
        'ο' | 'о' => "o",
        'π' | 'п' => "p",
        'ρ' | 'р' => "r",
        'σ' | 'с' => "s",
        'τ' | 'т' => "t",
        'υ' | 'у' => "u",
        'φ' | 'ф' => "f",
        'χ' | 'х' => "h",
        'ψ' => "ps",
        'ω' => "w",
        'Б' => "B",
        'В' => "V",
        'П' => "P",
        'Ж' => "Zh",
        'Й' => "J",
        'Ц' => "Ts",
        'Ч' => "Ch",
        'Ш' => "Sh",
        'Щ' => "Sh",
        'Ъ' => "U",
        'Ы' => "Y",
        'Ь' => "",
        'Э' => "E",
        'Ю' => "Yu",
        'Я' => "Ya",
        '€' => "euro",
        '£' => "pound",
        '©' => "(c)",
        '®' => "(r)",
        '™' => "tm",
        '…' => "...",
        '&' => "and",
        '|' => "or",
        '<' => "less",
        '>' => "greater",
        _ => "",
    }
}

pub fn slugify(input: &str, separator: &str) -> String {
    let separator = if separator.is_empty() { "-" } else { separator };
    let mut result = String::new();
    for character in input.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            result.push(character.to_ascii_lowercase());
        } else {
            let value = transliterate(character);
            if !value.is_empty() {
                result.push_str(&value.to_ascii_lowercase());
            } else if character.is_whitespace() {
                result.push(' ');
            }
        }
    }

    let mut collapsed = String::new();
    let mut separator_pending = false;
    for character in result.chars() {
        if character.is_whitespace() || character == '-' || character == '_' {
            separator_pending = !collapsed.is_empty();
        } else {
            if separator_pending {
                collapsed.push_str(separator);
                separator_pending = false;
            }
            collapsed.push(character);
        }
    }
    collapsed
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HtmlClipboardFormat {
    pub version: String,
    pub source_url: String,
    pub start_html: i64,
    pub end_html: i64,
    pub start_fragment: i64,
    pub end_fragment: i64,
    pub fragment: String,
}

impl HtmlClipboardFormat {
    pub fn parse(input: &[u8]) -> Option<Self> {
        let text = String::from_utf8(input.to_vec()).ok()?;
        let mut version = String::new();
        let mut source_url = String::new();
        let mut offsets = [None::<i64>; 4];
        for line in text.lines() {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            match name {
                "Version" => version = value.to_owned(),
                "SourceURL" => source_url = value.to_owned(),
                "StartHTML" => offsets[0] = value.trim().parse().ok(),
                "EndHTML" => offsets[1] = value.trim().parse().ok(),
                "StartFragment" => offsets[2] = value.trim().parse().ok(),
                "EndFragment" => offsets[3] = value.trim().parse().ok(),
                _ => {}
            }
            if line.starts_with("<html") {
                break;
            }
        }
        let start_fragment = offsets[2]?;
        let end_fragment = offsets[3]?;
        if start_fragment < 0 || end_fragment <= start_fragment {
            return None;
        }
        let start = usize::try_from(start_fragment).ok()?;
        let end = usize::try_from(end_fragment).ok()?;
        let fragment = text.get(start..end)?.trim().to_owned();
        (!fragment.is_empty()).then_some(Self {
            version,
            source_url,
            start_html: offsets[0].unwrap_or_default(),
            end_html: offsets[1].unwrap_or_default(),
            start_fragment,
            end_fragment,
            fragment,
        })
    }

    pub fn serialize(&self) -> Vec<u8> {
        let version = if self.version.is_empty() {
            "0.9"
        } else {
            &self.version
        };
        let fragment = &self.fragment;
        let mut result = format!(
            "Version:{version}\r\nStartHTML:00000000\r\nEndHTML:00000000\r\nStartFragment:00000000\r\nEndFragment:00000000\r\nSourceURL:{source_url}\r\n\r\n<html><body>\r\n<!--StartFragment-->",
            source_url = self.source_url,
        );
        let start_html = result.find("<html>").unwrap_or(result.len());
        let start_fragment = result.len();
        result.push_str(fragment);
        let end_fragment = result.len();
        result.push_str("\r\n<!--EndFragment-->\r\n</body>\r\n</html>");
        let end_html = result.len();
        result = result.replacen(
            "StartHTML:00000000",
            &format!("StartHTML:{start_html:08}"),
            1,
        );
        result = result.replacen("EndHTML:00000000", &format!("EndHTML:{end_html:08}"), 1);
        result = result.replacen(
            "StartFragment:00000000",
            &format!("StartFragment:{start_fragment:08}"),
            1,
        );
        result = result.replacen(
            "EndFragment:00000000",
            &format!("EndFragment:{end_fragment:08}"),
            1,
        );
        result.into_bytes()
    }

    pub fn aggregate(payloads: &[Option<&[u8]>], separator: &str) -> Option<Vec<u8>> {
        let mut fragments = Vec::new();
        let mut source_url = String::new();
        let mut version = String::new();
        for (index, payload) in payloads.iter().enumerate() {
            let payload = (*payload)?;
            let html = Self::parse(payload)?;
            fragments.push(html.fragment);
            if source_url.is_empty() {
                source_url = html.source_url;
            }
            if version.is_empty() {
                version = html.version;
            }
            if index + 1 < payloads.len() {
                let mut html_separator = String::new();
                let mut characters = separator.chars().peekable();
                while let Some(character) = characters.next() {
                    if character == '\r' {
                        if characters.peek() == Some(&'\n') {
                            characters.next();
                        }
                        html_separator.push_str("<br>");
                    } else if character == '\n' {
                        html_separator.push_str("<br>");
                    } else {
                        html_separator.push(character);
                    }
                }
                fragments.push(html_separator);
            }
        }
        let result = Self {
            version,
            source_url,
            start_html: 0,
            end_html: 0,
            start_fragment: 0,
            end_fragment: 0,
            fragment: fragments.concat(),
        }
        .serialize();
        Some(result)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DtoFormatPayload {
    pub format_name: String,
    pub original_size: usize,
    pub zlib_data: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DtoV1 {
    pub description: String,
    pub formats: Vec<DtoFormatPayload>,
}

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Read, Write};

impl DtoFormatPayload {
    pub fn from_plain(format_name: String, data: &[u8]) -> Result<Self, std::io::Error> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data)?;
        Ok(Self {
            format_name,
            original_size: data.len(),
            zlib_data: encoder.finish()?,
        })
    }

    pub fn decompress(&self) -> Result<Vec<u8>, std::io::Error> {
        let mut decoder = ZlibDecoder::new(self.zlib_data.as_slice());
        let mut data = Vec::new();
        decoder.read_to_end(&mut data)?;
        if data.len() != self.original_size {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "zlib payload size differs from original size",
            ));
        }
        Ok(data)
    }
}

pub fn append_text_payload(left: &[u8], right: &[u8], separator: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    if !left.is_empty() {
        result.extend_from_slice(left);
    }
    if !left.is_empty() && !right.is_empty() {
        result.extend_from_slice(separator);
    }
    if !right.is_empty() {
        result.extend_from_slice(right);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        aggregate_cf_text, aggregate_cf_unicode_text, aggregate_hdrop_paths, append_text_payload,
        crc32, crc32_update, md5_hex, normalize_legacy_text_whitespace, normalize_line_endings,
        normalize_rtf_for_crc, slugify, utf16le_to_string, utf8_to_utf16le, DtoFormatPayload,
        HtmlClipboardFormat,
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

    #[test]
    fn text_normalization_and_encoding_conversion_are_portable() {
        assert_eq!(normalize_legacy_text_whitespace(" \tDitto\r\n"), "Ditto");
        assert_eq!(normalize_line_endings("a\r\nb\rc"), "a\r\nb\r\nc");
        let utf16 = utf8_to_utf16le("Ditto 文");
        assert_eq!(utf16le_to_string(&utf16).unwrap(), "Ditto 文");
        assert!(utf16le_to_string(&[0x41]).is_err());
    }

    #[test]
    fn slugify_matches_legacy_separator_and_transliteration_contract() {
        assert_eq!(slugify("  Crème  Brûlée  ", "_"), "creme_brulee");
        assert_eq!(slugify("Álex déjà-vu", "-"), "alex-deja-vu");
        assert_eq!(slugify("Привет", "-"), "privet");
    }

    #[test]
    fn cf_html_parses_fragment_and_serializes_valid_offsets() {
        let serialized = HtmlClipboardFormat {
            version: "1".to_owned(),
            source_url: "https://example.com".to_owned(),
            start_html: 0,
            end_html: 0,
            start_fragment: 0,
            end_fragment: 0,
            fragment: "<b>Hi</b>".to_owned(),
        }
        .serialize();
        let round_trip = HtmlClipboardFormat::parse(&serialized).unwrap();
        assert_eq!(round_trip.fragment, "<b>Hi</b>");
        assert_eq!(round_trip.source_url, "https://example.com");
    }

    #[test]
    fn dto_format_payload_round_trips_zlib_and_rejects_size_mismatch() {
        let payload = DtoFormatPayload::from_plain("CF_TEXT".to_owned(), b"Ditto\0").unwrap();
        assert_eq!(payload.original_size, 6);
        assert_eq!(payload.decompress().unwrap(), b"Ditto\0");

        let mismatch = DtoFormatPayload {
            original_size: 99,
            ..payload
        };
        assert!(mismatch.decompress().is_err());
    }

    #[test]
    fn dto_append_text_values_uses_crlf_separator() {
        assert_eq!(append_text_payload(b"one", b"two", b"\r\n"), b"one\r\ntwo");
        assert_eq!(append_text_payload(b"", b"two", b"\r\n"), b"two");
    }
}

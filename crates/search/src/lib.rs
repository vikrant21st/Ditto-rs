#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchQuery {
    pub text: String,
}

pub fn wildcard_matches(pattern: &str, value: &str, limit_chars: &str) -> bool {
    let pattern: Vec<u16> = pattern.encode_utf16().collect();
    let value: Vec<u16> = value.encode_utf16().collect();
    let limit_chars: Vec<u16> = limit_chars.encode_utf16().collect();
    let mut any = false;
    let mut next_is_optional = false;
    let mut value_index = 0;
    let mut pattern_index = 0;

    while value_index < value.len() {
        if pattern_index >= pattern.len() {
            return false;
        }

        if pattern[pattern_index] == u16::from(b'*') {
            pattern_index += 1;
            if pattern_index >= pattern.len() {
                while !limit_chars.is_empty() && value_index < value.len() {
                    if !limit_chars.contains(&value[value_index]) {
                        return false;
                    }
                    value_index += 1;
                }
                return true;
            }
            any = true;
            next_is_optional = false;
            continue;
        }

        if pattern[pattern_index] == u16::from(b'^') {
            pattern_index += 1;
            next_is_optional = true;
            continue;
        }

        let authorized = limit_chars.is_empty() || limit_chars.contains(&value[value_index]);
        let current = pattern[pattern_index];
        if current == value[value_index]
            || (current == u16::from(b'?') && authorized)
            || (next_is_optional && !(any && authorized))
        {
            if current == value[value_index] {
                any = false;
            }
            if current == value[value_index] || current == u16::from(b'?') {
                value_index += 1;
            }
            pattern_index += 1;
            next_is_optional = false;
        } else if any && authorized {
            value_index += 1;
        } else {
            return false;
        }
    }

    if pattern.get(pattern_index) == Some(&u16::from(b'^')) {
        next_is_optional = true;
        pattern_index += 1;
    }

    while (pattern.get(pattern_index) == Some(&u16::from(b'*'))) || next_is_optional {
        pattern_index += 1;
        next_is_optional = false;
        if pattern.get(pattern_index) == Some(&u16::from(b'^')) {
            next_is_optional = true;
            pattern_index += 1;
        }
    }

    pattern_index >= pattern.len()
}

pub fn regex_matches_exact(pattern: &str, value: &str) -> Result<bool, regex::Error> {
    let anchored_pattern = format!(r"\A(?:{pattern})\z");
    Ok(regex::Regex::new(&anchored_pattern)?.is_match(value))
}

#[cfg(test)]
mod tests {
    use super::{regex_matches_exact, wildcard_matches};

    #[test]
    fn wildcard_supports_stars_questions_and_optional_units() {
        assert!(wildcard_matches("a*e", "active", ""));
        assert!(wildcard_matches("colo^ur", "color", ""));
        assert!(wildcard_matches("colo^ur", "colour", ""));
        assert!(wildcard_matches("file?.txt", "file1.txt", ""));
        assert!(!wildcard_matches("file?.txt", "file.txt", ""));
    }

    #[test]
    fn wildcard_respects_limit_characters_for_wildcards() {
        assert!(wildcard_matches("*.exe", "DITTO.exe", "DITTO.exe"));
        assert!(!wildcard_matches("*.exe", "Ditto.exe", "DITTO.exe"));
        assert!(!wildcard_matches("?.exe", "b.exe", "a.exe"));
    }

    #[test]
    fn wildcard_consumes_patterns_and_values_as_utf16_units() {
        assert!(wildcard_matches("*.txt", "文書.txt", ""));
        assert!(!wildcard_matches("?.txt", "😀.txt", ""));
    }

    #[test]
    fn regex_uses_whole_string_matching_and_reports_invalid_patterns() {
        assert!(regex_matches_exact(r"\d{4}", "2026").unwrap());
        assert!(!regex_matches_exact(r"\d{4}", "year 2026").unwrap());
        assert!(regex_matches_exact("(", "anything").is_err());
    }
}

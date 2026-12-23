//! Names of refs and ref types, and the texts typed by admins.

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// Characters a ref name or an alias can have.
pub const MAXIMUM_NAME_LENGTH: usize = 200;
/// Characters a ref type key or translated name can have.
pub const MAXIMUM_TYPE_NAME_LENGTH: usize = 60;
/// Characters a caption or the text of a ref can have when typed.
pub const MAXIMUM_TEXT_LENGTH: usize = 20_000;

/// What makes two names the same: their letters, ignoring case.
#[must_use]
pub fn name_key(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// What searching and type names compare: the letters, ignoring case and accents.
#[must_use]
pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .collect()
}

fn collapsed(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .nfc()
        .collect()
}

/// A ref name or alias: trimmed, inner white space collapsed, not empty, not too long.
#[must_use]
pub fn ref_name(text: &str) -> Option<String> {
    let name = collapsed(text);
    let valid = !name.is_empty()
        && name.chars().count() <= MAXIMUM_NAME_LENGTH
        && !name.chars().any(char::is_control);
    valid.then_some(name)
}

/// The name of a ref type, which has none of the characters of the syntax.
#[must_use]
pub fn ref_type_name(text: &str) -> Option<String> {
    let name = collapsed(text);
    let valid = !name.is_empty()
        && name.chars().count() <= MAXIMUM_TYPE_NAME_LENGTH
        && !name.chars().any(|character| {
            character.is_control() || matches!(character, '/' | '\\' | '|' | '[' | ']' | '#')
        });
    valid.then_some(name)
}

/// A name made valid from a value that nobody typed, such as a keyword of a file.
#[must_use]
pub fn cleaned_ref_name(value: &str) -> Option<String> {
    let text: String = value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let name: String = collapsed(&text).chars().take(MAXIMUM_NAME_LENGTH).collect();
    ref_name(&name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidText {
    TooLong,
    ControlCharacter,
}

/// A typed text: line breaks written one way, trimmed, without control characters.
///
/// The length is only checked for a text that was typed: rewriting paths may lengthen a
/// stored one.
pub fn typed_text(text: &str) -> Result<String, InvalidText> {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    if text
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\t'))
    {
        return Err(InvalidText::ControlCharacter);
    }
    if text.chars().count() > MAXIMUM_TEXT_LENGTH {
        return Err(InvalidText::TooLong);
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned_and_compared() {
        assert_eq!(ref_name("  New\t\n York "), Some("New York".to_owned()));
        assert_eq!(ref_name(" "), None);
        assert_eq!(ref_name(&"a".repeat(201)), None);
        assert_eq!(cleaned_ref_name("a\0b"), Some("a b".to_owned()));
        assert_eq!(name_key("Évry"), name_key("évry"));
        assert_ne!(name_key("Évry"), name_key("Evry"));
        assert_eq!(fold("Évry"), fold("EVRY"));
        assert_eq!(ref_type_name("a/b"), None);
    }
}

//! A validated collection name. It becomes a SurrealDB database name inside
//! `DEFINE DATABASE`, where identifiers cannot be bind parameters.

use crate::error::AppError;

const MAX_NAME_LENGTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionName(String);

impl CollectionName {
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        if is_valid_name(raw) {
            Ok(Self(raw.to_string()))
        } else {
            Err(AppError::InvalidCollectionName {
                name: raw.to_string(),
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_valid_name(raw: &str) -> bool {
    let mut characters = raw.chars();
    let starts_with_lowercase_letter: bool = characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase());
    starts_with_lowercase_letter
        && raw.len() <= MAX_NAME_LENGTH
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_name_rules() {
        let too_long: String = "a".repeat(MAX_NAME_LENGTH + 1);
        let longest: String = "a".repeat(MAX_NAME_LENGTH);
        let accepted: Vec<&str> = vec!["thesis", "library_2026", "a", &longest];
        let rejected: Vec<&str> = vec![
            "Thesis",
            "my-papers",
            "a b",
            "",
            "1abc",
            "_abc",
            "naïve",
            "a;b",
            "a\n",
            &too_long,
        ];
        for name in accepted {
            let parsed = CollectionName::parse(name).expect(name);
            assert_eq!(parsed.as_str(), name);
        }
        for name in rejected {
            assert_eq!(
                CollectionName::parse(name),
                Err(AppError::InvalidCollectionName {
                    name: name.to_string()
                }),
                "{name:?}"
            );
        }
    }

    #[test]
    fn rejection_message_states_the_rule() {
        let message: String = CollectionName::parse("Bad Name").unwrap_err().to_string();
        assert!(message.contains("[a-z][a-z0-9_]{0,63}"), "{message}");
    }
}

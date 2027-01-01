//! Error type shared by the whole library.

use thiserror::Error;

use crate::Format;

/// Anything that can go wrong while reading a report or a configuration file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Error {
    /// A report does not respect its format.
    #[error("invalid {}{}: {message}", .format.name(), at_line(*.line))]
    Parse {
        /// Format the report was parsed as.
        format: Format,
        /// 1-based line where the problem was found, when known.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The configuration file is invalid.
    #[error("invalid configuration{}: {message}", at_line(*.line))]
    Config {
        /// 1-based line where the problem was found, when known.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The format name is unknown.
    #[error("unknown format `{0}`")]
    UnknownFormat(String),
    /// The format cannot be guessed from the content.
    #[error("cannot detect the report format, specify it explicitly")]
    UndetectedFormat,
    /// The input is a coverage.py SQLite database.
    #[error(
        "coverage.py databases do not list the lines that were missed; \
         export them first with `coverage lcov`, `coverage xml` or `coverage json`"
    )]
    CoverageDatabase,
    /// The input is not valid UTF-8.
    #[error("the report is not valid UTF-8")]
    NotUtf8,
}

/// Location part of a message, empty when the line is unknown.
fn at_line(line: Option<usize>) -> String {
    line.map_or_else(String::new, |line| format!(" at line {line}"))
}

/// Converts a byte offset into a 1-based line number.
pub(crate) fn line_at(input: &str, offset: usize) -> usize {
    let end = offset.min(input.len());
    1 + input.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_with_line_mentions_format_and_line() {
        let error = Error::Parse {
            format: Format::Lcov,
            line: Some(3),
            message: "oops".into(),
        };
        assert_eq!(error.to_string(), "invalid lcov at line 3: oops");
    }

    #[test]
    fn test_display_without_line_omits_location() {
        let error = Error::Config {
            line: None,
            message: "oops".into(),
        };
        assert_eq!(error.to_string(), "invalid configuration: oops");
    }

    #[test]
    fn test_display_coverage_database_is_a_single_line() {
        assert_eq!(
            Error::CoverageDatabase.to_string(),
            "coverage.py databases do not list the lines that were missed; \
             export them first with `coverage lcov`, `coverage xml` or `coverage json`"
        );
    }

    #[test]
    fn test_display_unknown_format_mentions_name() {
        let error = Error::UnknownFormat("foo".into());
        assert_eq!(error.to_string(), "unknown format `foo`");
    }

    #[test]
    fn test_line_at_counts_newlines_before_offset() {
        assert_eq!(line_at("a\nb\nc", 0), 1);
        assert_eq!(line_at("a\nb\nc", 4), 3);
        assert_eq!(line_at("a\nb\nc", 99), 3);
    }
}

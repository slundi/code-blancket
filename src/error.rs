//! Error type shared by the whole library.

use std::fmt;

use crate::Format;

/// Anything that can go wrong while reading a report or a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A report does not respect its format.
    Parse {
        /// Format the report was parsed as.
        format: Format,
        /// 1-based line where the problem was found, when known.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The configuration file is invalid.
    Config {
        /// 1-based line where the problem was found, when known.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The format name is unknown.
    UnknownFormat(String),
    /// The format cannot be guessed from the content.
    UndetectedFormat,
    /// The input is a coverage.py SQLite database.
    CoverageDatabase,
    /// The input is not valid UTF-8.
    NotUtf8,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, line, message) = match self {
            Self::Parse {
                format,
                line,
                message,
            } => (format.name(), line, message),
            Self::Config { line, message } => ("configuration", line, message),
            Self::UnknownFormat(name) => return write!(f, "unknown format `{name}`"),
            Self::UndetectedFormat => {
                return f.write_str("cannot detect the report format, specify it explicitly");
            }
            Self::CoverageDatabase => {
                return f.write_str(
                    "coverage.py databases do not list the lines that were missed; \
                     export them first with `coverage lcov`, `coverage xml` or `coverage json`",
                );
            }
            Self::NotUtf8 => return f.write_str("the report is not valid UTF-8"),
        };
        write!(f, "invalid {what}")?;
        if let Some(line) = line {
            write!(f, " at line {line}")?;
        }
        write!(f, ": {message}")
    }
}

impl std::error::Error for Error {}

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
    fn test_line_at_counts_newlines_before_offset() {
        assert_eq!(line_at("a\nb\nc", 0), 1);
        assert_eq!(line_at("a\nb\nc", 4), 3);
        assert_eq!(line_at("a\nb\nc", 99), 3);
    }
}

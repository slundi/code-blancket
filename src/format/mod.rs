//! Supported report formats.

mod cobertura;
mod go;
mod jacoco;
mod lcov;
mod slipcover;
mod xml;

use std::io::{self, Write};
use std::str::FromStr;

use crate::{Error, Report};

/// A format that can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Format {
    /// LCOV tracefile (`lcov.info`).
    Lcov,
    /// Cobertura XML.
    Cobertura,
    /// JaCoCo XML.
    Jacoco,
    /// Slipcover JSON, and coverage.py JSON which has the same structure.
    Slipcover,
    /// Go cover profile (`go test -coverprofile`).
    Go,
}

impl Format {
    /// Name of the format on the command line.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Lcov => "lcov",
            Self::Cobertura => "cobertura",
            Self::Jacoco => "jacoco",
            Self::Slipcover => "slipcover",
            Self::Go => "go",
        }
    }

    /// Guesses the format from the content of a report.
    ///
    /// # Examples
    ///
    /// ```
    /// use code_blancket::Format;
    /// assert_eq!(Format::detect("TN:\nSF:src/main.rs\n"), Ok(Format::Lcov));
    /// ```
    pub fn detect(input: &str) -> Result<Self, Error> {
        let input = without_bom(input);
        let start = input.trim_start();
        let format = if start.starts_with('{') {
            Some(Self::Slipcover)
        } else if start.starts_with('<') {
            xml::detect(input)
        } else if start.starts_with("mode:") {
            Some(Self::Go)
        } else {
            input
                .lines()
                .any(|line| line.starts_with("TN:") || line.starts_with("SF:"))
                .then_some(Self::Lcov)
        };
        format.ok_or(Error::UndetectedFormat)
    }

    /// Parses a report.
    pub fn parse(self, input: &str) -> Result<Report, Error> {
        let input = without_bom(input);
        match self {
            Self::Lcov => lcov::parse(input),
            Self::Cobertura => cobertura::parse(input),
            Self::Jacoco => jacoco::parse(input),
            Self::Slipcover => slipcover::parse(input),
            Self::Go => go::parse(input),
        }
    }

    /// Parses the raw content of a file, detecting its format unless one is given.
    pub fn parse_bytes(input: &[u8], format: Option<Self>) -> Result<Report, Error> {
        if input.starts_with(b"SQLite format 3\0") {
            return Err(Error::CoverageDatabase);
        }
        let input = str::from_utf8(input).map_err(|_| Error::NotUtf8)?;
        format.map_or_else(|| Self::detect(input), Ok)?.parse(input)
    }

    fn error(self, line: Option<usize>, message: impl Into<String>) -> Error {
        Error::Parse {
            format: self,
            line,
            message: message.into(),
        }
    }
}

impl FromStr for Format {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        [
            Self::Lcov,
            Self::Cobertura,
            Self::Jacoco,
            Self::Slipcover,
            Self::Go,
        ]
        .into_iter()
        .find(|format| format.name() == name)
        .ok_or_else(|| Error::UnknownFormat(name.to_owned()))
    }
}

/// A format that can be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputFormat {
    /// LCOV tracefile.
    Lcov,
    /// Cobertura XML.
    Cobertura,
}

impl OutputFormat {
    /// Serializes a report. The output only depends on the report, so it is reproducible.
    pub fn write(self, report: &Report, out: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Lcov => lcov::write(report, out),
            Self::Cobertura => cobertura::write(report, out),
        }
    }
}

impl FromStr for OutputFormat {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "lcov" => Ok(Self::Lcov),
            "cobertura" => Ok(Self::Cobertura),
            _ => Err(Error::UnknownFormat(name.to_owned())),
        }
    }
}

fn without_bom(input: &str) -> &str {
    input.strip_prefix('\u{feff}').unwrap_or(input)
}

/// Parses an execution count. Counters that overflowed are written as negative numbers by some
/// versions of gcov: their real value is lost, so they count as not executed.
fn parse_hits(value: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .or_else(|_| value.parse::<i64>().map(|_| 0))
        .map_err(|_| format!("invalid execution count `{value}`"))
}

fn parse_line_number(value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|_| format!("invalid line number `{value}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_recognizes_each_format() {
        for (input, expected) in [
            ("\u{feff}TN:\nSF:a\n", Format::Lcov),
            ("# comment\nSF:a\n", Format::Lcov),
            (
                "<?xml version=\"1.0\"?><coverage line-rate=\"1\">",
                Format::Cobertura,
            ),
            ("<!DOCTYPE report><report name=\"x\">", Format::Jacoco),
            (" {\"files\": {}}", Format::Slipcover),
            ("mode: atomic\n", Format::Go),
        ] {
            assert_eq!(Format::detect(input), Ok(expected), "{input}");
        }
    }

    #[test]
    fn test_detect_unknown_content_returns_error() {
        // The last one is a Clover report, which has the same root element as Cobertura.
        for input in [
            "",
            "hello",
            "<html/>",
            "<coverage generated=\"1\" clover=\"4\"/>",
        ] {
            assert_eq!(
                Format::detect(input),
                Err(Error::UndetectedFormat),
                "{input}"
            );
        }
    }

    #[test]
    fn test_parse_bytes_rejects_binary_inputs() {
        assert_eq!(
            Format::parse_bytes(b"SQLite format 3\0...", None),
            Err(Error::CoverageDatabase)
        );
        assert_eq!(Format::parse_bytes(b"SF:\xff", None), Err(Error::NotUtf8));
    }

    #[test]
    fn test_from_str_accepts_names_only() {
        assert_eq!("jacoco".parse(), Ok(Format::Jacoco));
        assert_eq!("go".parse(), Ok(Format::Go));
        assert_eq!("cobertura".parse(), Ok(OutputFormat::Cobertura));
        assert!("clover".parse::<Format>().is_err());
        assert!("jacoco".parse::<OutputFormat>().is_err());
    }

    #[test]
    fn test_parse_hits_treats_overflowed_counter_as_zero() {
        assert_eq!(parse_hits("12"), Ok(12));
        assert_eq!(parse_hits("-5"), Ok(0));
        assert!(parse_hits("x").is_err());
    }
}

//! Configuration file, in TOML.

use toml_span::de_helpers::TableHelper;
use toml_span::{DeserError, Deserialize, Error as TomlError, ErrorKind, Spanned, Value};

use crate::error::line_at;
use crate::{Error, PathNormalizer};

/// Content of `code-blancket.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// Rules of the `[paths]` table.
    pub paths: PathNormalizer,
}

impl Config {
    /// Parses the configuration. Unknown keys are rejected to catch typos.
    ///
    /// # Examples
    ///
    /// ```
    /// let config = code_blancket::Config::parse("[paths]\nstrip = [\"/app\"]")?;
    /// assert_eq!(config.paths.apply("/app/a.py"), "a.py");
    /// # Ok::<(), code_blancket::Error>(())
    /// ```
    pub fn parse(input: &str) -> Result<Self, Error> {
        toml_span::parse(input)
            .map_err(DeserError::from)
            .and_then(|mut value| Self::deserialize(&mut value))
            .map_err(|error| {
                let first = error.errors.first();
                Error::Config {
                    line: first.map(|e| line_at(input, error_offset(e))),
                    message: first.map_or_else(|| "unknown error".into(), ToString::to_string),
                }
            })
    }
}

/// Offset of an error. Unknown keys are reported on their whole table, so look at the key itself.
fn error_offset(error: &TomlError) -> usize {
    match &error.kind {
        ErrorKind::UnexpectedKeys { keys, .. } => {
            keys.first().map_or(error.span, |(_, span)| *span)
        }
        _ => error.span,
    }
    .start
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize(value: &mut Value<'de>) -> Result<Self, DeserError> {
        let mut table = TableHelper::new(value)?;
        let paths = table.optional::<Paths>("paths");
        table.finalize(None)?;
        Ok(Self {
            paths: paths.map(|p| p.0).unwrap_or_default(),
        })
    }
}

struct Paths(PathNormalizer);

impl<'de> Deserialize<'de> for Paths {
    fn deserialize(value: &mut Value<'de>) -> Result<Self, DeserError> {
        let mut table = TableHelper::new(value)?;
        let strip = table.optional::<Vec<String>>("strip");
        let remap = table.optional::<Vec<Remap>>("remap");
        table.finalize(None)?;

        let mut paths = PathNormalizer::default();
        for dir in strip.unwrap_or_default() {
            paths.strip(&dir);
        }
        for rule in remap.unwrap_or_default() {
            paths.remap(&rule.from, &rule.to);
        }
        Ok(Self(paths))
    }
}

struct Remap {
    from: String,
    to: String,
}

impl<'de> Deserialize<'de> for Remap {
    fn deserialize(value: &mut Value<'de>) -> Result<Self, DeserError> {
        let mut table = TableHelper::new(value)?;
        let from = table.required_s::<String>("from");
        let to = table.required::<String>("to");
        table.finalize(None)?;
        let Spanned { value: from, span } = from?;
        if crate::normalize(&from).is_empty() {
            let kind = ErrorKind::Custom("`from` must name a directory".into());
            return Err(TomlError::from((kind, span)).into());
        }
        Ok(Self { from, to: to? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_empty_input_returns_default() {
        assert_eq!(Config::parse(""), Ok(Config::default()));
    }

    #[test]
    fn test_parse_reads_strip_and_remap() {
        let config = Config::parse(
            "[paths]\nstrip = [\"/app\"]\nremap = [{ from = \"com\", to = \"java/com\" }]",
        )
        .unwrap();
        assert_eq!(config.paths.apply("/app/com/A.java"), "java/com/A.java");
    }

    #[test]
    fn test_parse_invalid_input_returns_line() {
        for (input, expected) in [
            ("\n[paths\n", 2),
            ("[paths]\nstripp = []", 2),
            ("[paths]\n\nstrip = [1]", 3),
            ("[paths]\nremap = [{ from = \"\", to = \"x\" }]", 2),
            ("[paths]\nremap = [{ from = \"x\" }]", 2),
        ] {
            let Err(Error::Config { line, .. }) = Config::parse(input) else {
                panic!("{input:?} should be rejected");
            };
            assert_eq!(line, Some(expected), "{input:?}");
        }
    }
}

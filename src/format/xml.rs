//! Helpers shared by the XML formats.

use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};

use super::Format;
use crate::error::line_at;
use crate::{Error, Report};

/// Receives the elements of a document.
pub(super) trait Handler {
    /// An element starts.
    fn open(&mut self, element: &Element<'_>) -> Result<(), String>;
    /// An element ends; `text` is the text since the previous tag.
    fn close(&mut self, name: &str, text: &str) -> Result<(), String>;
    /// The document is complete.
    fn finish(self) -> Report;
}

/// Opening tag of an element.
pub(super) struct Element<'a>(&'a BytesStart<'a>);

impl Element<'_> {
    pub(super) fn is(&self, name: &str) -> bool {
        self.0.name().as_ref() == name
    }

    /// Value of an optional attribute.
    pub(super) fn get(&self, name: &str) -> Result<Option<String>, String> {
        let attribute = self.0.try_get_attribute(name).map_err(|e| e.to_string())?;
        attribute
            .map(|a| {
                unescape(&a.value)
                    .map(|v| v.into_owned())
                    .map_err(|e| e.to_string())
            })
            .transpose()
    }

    /// Value of a mandatory attribute.
    pub(super) fn require(&self, name: &str) -> Result<String, String> {
        self.get(name)?
            .ok_or_else(|| format!("missing attribute `{name}`"))
    }
}

/// Reads a whole document whose root element must be `root`.
pub(super) fn read(
    format: Format,
    root: &str,
    input: &str,
    mut handler: impl Handler,
) -> Result<Report, Error> {
    let mut reader = Reader::from_str(input);
    reader.config_mut().expand_empty_elements = true;
    let mut depth = 0_usize;
    let mut seen_root = false;
    let mut text = String::new();
    loop {
        let event = reader.read_event().map_err(|e| {
            let offset = usize::try_from(reader.error_position()).unwrap_or(usize::MAX);
            format.error(Some(line_at(input, offset)), e.to_string())
        })?;
        let result = match event {
            Event::Start(tag) => {
                text.clear();
                let element = Element(&tag);
                if depth == 0 && !element.is(root) {
                    Err(format!("the root element must be `{root}`"))
                } else {
                    depth += 1;
                    seen_root = true;
                    handler.open(&element)
                }
            }
            Event::End(tag) => {
                depth = depth.saturating_sub(1);
                let result = handler.close(tag.name().as_ref(), text.trim());
                text.clear();
                result
            }
            Event::Text(content) => {
                text.push_str(&content);
                Ok(())
            }
            Event::CData(content) => {
                text.push_str(&content);
                Ok(())
            }
            // Entities are reported apart from the text that surrounds them.
            Event::GeneralRef(entity) => unescape(&format!("&{};", &*entity))
                .map(|value| text.push_str(&value))
                .map_err(|e| e.to_string()),
            Event::Eof if depth > 0 || !seen_root => Err("the document is truncated".into()),
            Event::Eof => return Ok(handler.finish()),
            _ => Ok(()),
        };
        result.map_err(|message| {
            let offset = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
            format.error(Some(line_at(input, offset)), message)
        })?;
    }
}

/// Guesses the format from the root element.
pub(super) fn detect(input: &str) -> Option<Format> {
    let mut reader = Reader::from_str(input);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) => {
                let element = Element(&tag);
                // Clover also uses `coverage`, but only Cobertura has this attribute.
                let cobertura = element.is("coverage") && element.get("line-rate").ok()?.is_some();
                return if cobertura {
                    Some(Format::Cobertura)
                } else {
                    element.is("report").then_some(Format::Jacoco)
                };
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

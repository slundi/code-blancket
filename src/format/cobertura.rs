//! Cobertura XML reports.

use std::collections::BTreeMap;
use std::io::{self, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesText, Event};

use super::xml::{self, Element, Handler};
use super::{Format, parse_hits, parse_line_number};
use crate::path::{is_absolute, join};
use crate::{BranchCounts, Counter, Error, FileCoverage, Report, Summary, normalize};

/// Reads a report.
pub(super) fn parse(input: &str) -> Result<Report, Error> {
    xml::read(Format::Cobertura, "coverage", input, Parser::default())
}

#[derive(Default)]
struct Parser {
    sources: Vec<String>,
    files: Vec<(String, FileCoverage)>,
    class: Option<Class>,
}

#[derive(Default)]
struct Class {
    name: String,
    filename: String,
    coverage: FileCoverage,
    /// Lines found inside methods, normally repeated at the class level.
    method_lines: FileCoverage,
    method: Option<Method>,
}

#[derive(Default)]
struct Method {
    name: String,
    /// Line number and hits of the first line.
    first: Option<(u32, u64)>,
}

impl Handler for Parser {
    fn open(&mut self, element: &Element<'_>) -> Result<(), String> {
        if element.is("class") {
            self.class = Some(Class {
                name: element.get("name")?.unwrap_or_default(),
                filename: element.require("filename")?,
                ..Class::default()
            });
        } else if element.is("method") {
            let class = self.class.as_mut().ok_or("method outside of a class")?;
            let method = element.require("name")? + &element.get("signature")?.unwrap_or_default();
            // Tools for languages without classes name the class after the file.
            let file_name = class.filename.rsplit(['/', '\\']).next();
            let name = if class.name.is_empty() || file_name == Some(&class.name) {
                method
            } else {
                format!("{}.{method}", class.name)
            };
            class.method = Some(Method { name, first: None });
        } else if element.is("line") {
            let class = self.class.as_mut().ok_or("line outside of a class")?;
            let number = parse_line_number(&element.require("number")?)?;
            let hits = parse_hits(&element.require("hits")?)?;
            let coverage = match &mut class.method {
                Some(method) => {
                    if method.first.is_none_or(|(first, _)| number < first) {
                        method.first = Some((number, hits));
                    }
                    &mut class.method_lines
                }
                None => &mut class.coverage,
            };
            coverage.add_line(number, hits);
            if let Some(conditions) = element.get("condition-coverage")? {
                coverage.add_branch_counts(number, parse_conditions(&conditions)?);
            }
        }
        Ok(())
    }

    fn close(&mut self, name: &str, text: &str) -> Result<(), String> {
        match name {
            "source" if !text.is_empty() => self.sources.push(normalize(text)),
            "method" => {
                if let Some(class) = &mut self.class
                    && let Some(Method {
                        name,
                        first: Some((line, hits)),
                    }) = class.method.take()
                {
                    class.coverage.add_function(name, line, hits);
                }
            }
            "class" => {
                if let Some(mut class) = self.class.take() {
                    if class.coverage.lines.is_empty() {
                        class.coverage.merge(class.method_lines);
                    }
                    self.files.push((class.filename, class.coverage));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn finish(mut self) -> Report {
        self.sources.sort();
        self.sources.dedup();
        let mut report = Report::default();
        for (filename, coverage) in self.files {
            let filename = normalize(&filename);
            // With several sources, nothing tells which one the file belongs to.
            let path = match self.sources.as_slice() {
                [source] if !is_absolute(&filename) => join(source, &filename),
                _ => filename,
            };
            report.add_file(path, coverage);
        }
        report
    }
}

/// Parses `50% (1/2)`.
fn parse_conditions(value: &str) -> Result<BranchCounts, String> {
    let counts = || {
        let (covered, total) = value
            .split_once('(')?
            .1
            .strip_suffix(')')?
            .split_once('/')?;
        let counts = BranchCounts {
            covered: covered.parse().ok()?,
            total: total.parse().ok()?,
        };
        (counts.covered <= counts.total).then_some(counts)
    };
    counts().ok_or_else(|| format!("invalid condition-coverage `{value}`"))
}

/// Writes a report.
pub(super) fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    write_report(&mut Writer::new_with_indent(&mut *out, ' ', 2), report)?;
    writeln!(out)
}

/// Ratio as text. Having nothing to cover counts as fully covered, like Cobertura does.
fn rate(counter: Counter) -> String {
    format!("{:.4}", counter.ratio().unwrap_or(1.0))
}

fn write_report(xml: &mut Writer<impl Write>, report: &Report) -> io::Result<()> {
    let mut packages: BTreeMap<&str, Vec<(&str, &str, &FileCoverage)>> = BTreeMap::new();
    for (path, file) in &report.files {
        let (package, name) = path.rsplit_once('/').unwrap_or(("", path));
        packages
            .entry(package)
            .or_default()
            .push((path, name, file));
    }
    let Summary {
        lines, branches, ..
    } = report.summary();

    xml.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    xml.create_element("coverage")
        .with_attributes([
            ("line-rate", rate(lines).as_str()),
            ("branch-rate", &rate(branches)),
            ("lines-covered", &lines.covered.to_string()),
            ("lines-valid", &lines.total.to_string()),
            ("branches-covered", &branches.covered.to_string()),
            ("branches-valid", &branches.total.to_string()),
            ("complexity", "0"),
            (
                "version",
                concat!("code-blancket ", env!("CARGO_PKG_VERSION")),
            ),
            // Mandatory, but a real date would make the output change on each run.
            ("timestamp", "0"),
        ])
        .write_inner_content(|xml| {
            xml.create_element("sources").write_inner_content(|xml| {
                xml.create_element("source")
                    .write_text_content(BytesText::new("."))?;
                Ok(())
            })?;
            xml.create_element("packages").write_inner_content(|xml| {
                packages
                    .iter()
                    .try_for_each(|(name, files)| write_package(xml, name, files))
            })?;
            Ok(())
        })?;
    Ok(())
}

fn write_package(
    xml: &mut Writer<impl Write>,
    name: &str,
    files: &[(&str, &str, &FileCoverage)],
) -> io::Result<()> {
    let mut total = Summary::default();
    for (_, _, file) in files {
        total += file.summary();
    }
    xml.create_element("package")
        .with_attributes([
            ("name", name),
            ("line-rate", &rate(total.lines)),
            ("branch-rate", &rate(total.branches)),
            ("complexity", "0"),
        ])
        .write_inner_content(|xml| {
            xml.create_element("classes").write_inner_content(|xml| {
                files
                    .iter()
                    .try_for_each(|(path, name, file)| write_class(xml, path, name, file))
            })?;
            Ok(())
        })?;
    Ok(())
}

fn write_class(
    xml: &mut Writer<impl Write>,
    path: &str,
    name: &str,
    file: &FileCoverage,
) -> io::Result<()> {
    let summary = file.summary();
    xml.create_element("class")
        .with_attributes([
            ("name", name),
            ("filename", path),
            ("line-rate", &rate(summary.lines)),
            ("branch-rate", &rate(summary.branches)),
            ("complexity", "0"),
        ])
        .write_inner_content(|xml| {
            xml.create_element("methods").write_inner_content(|xml| {
                for (name, function) in &file.functions {
                    let rate = if function.hits > 0 { "1" } else { "0" };
                    xml.create_element("method")
                        .with_attributes([
                            ("name", name.as_str()),
                            ("signature", ""),
                            ("line-rate", rate),
                            ("branch-rate", rate),
                            ("complexity", "0"),
                        ])
                        .write_inner_content(|xml| {
                            xml.create_element("lines").write_inner_content(|xml| {
                                write_line(xml, function.line, function.hits, None)
                            })?;
                            Ok(())
                        })?;
                }
                Ok(())
            })?;
            xml.create_element("lines").write_inner_content(|xml| {
                for (line, hits) in &file.lines {
                    let branches = file.branches.get(line).map(|b| b.counts());
                    write_line(xml, *line, *hits, branches)?;
                }
                Ok(())
            })?;
            Ok(())
        })?;
    Ok(())
}

fn write_line(
    xml: &mut Writer<impl Write>,
    number: u32,
    hits: u64,
    branches: Option<BranchCounts>,
) -> io::Result<()> {
    let line = xml
        .create_element("line")
        .with_attribute(("number", number.to_string().as_str()))
        .with_attribute(("hits", hits.to_string().as_str()));
    match branches.filter(|b| b.total > 0) {
        Some(BranchCounts { covered, total }) => {
            let percent = u64::from(covered) * 100 / u64::from(total);
            let conditions = format!("{percent}% ({covered}/{total})");
            line.with_attribute(("branch", "true"))
                .with_attribute(("condition-coverage", conditions.as_str()))
                .write_empty()?;
        }
        None => {
            line.with_attribute(("branch", "false")).write_empty()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Function;

    fn report(sources: &str, classes: &str) -> Result<Report, Error> {
        parse(&format!(
            "<?xml version=\"1.0\"?>\n<coverage line-rate=\"0\"><sources>{sources}</sources>\
             <packages><package><classes>{classes}</classes></package></packages></coverage>"
        ))
    }

    #[test]
    fn test_parse_does_not_count_method_lines_twice() {
        let line = r#"<line number="3" hits="2" branch="true" condition-coverage="50% (1/2)"/>"#;
        let report = report(
            "",
            &format!(
                r#"<class name="a.B" filename="a/B.java"><methods>
                <method name="run" signature="()V"><lines>{line}</lines></method>
                </methods><lines>{line}<line number="4" hits="0"/></lines></class>"#
            ),
        )
        .unwrap();
        let file = &report.files["a/B.java"];
        assert_eq!(file.lines, BTreeMap::from([(3, 2), (4, 0)]));
        assert_eq!(file.functions["a.B.run()V"], Function { line: 3, hits: 2 });
        assert_eq!(
            file.summary().branches,
            Counter {
                covered: 1,
                total: 2
            }
        );
    }

    #[test]
    fn test_parse_uses_method_lines_when_class_has_none() {
        let report = report(
            "",
            r#"<class name="B" filename="B"><methods><method name="f"><lines>
            <line number="3" hits="1"/></lines></method></methods><lines/></class>"#,
        )
        .unwrap();
        assert_eq!(report.files["B"].lines, BTreeMap::from([(3, 1)]));
    }

    #[test]
    fn test_parse_joins_single_source_only() {
        let class = r#"<class name="a" filename="a.py"><lines/></class>"#;
        for (sources, expected) in [
            ("", "a.py"),
            ("<source>.</source>", "a.py"),
            ("<source>/x &amp; y/src</source>", "/x & y/src/a.py"),
            ("<source>/x</source><source>/y</source>", "a.py"),
        ] {
            let report = report(sources, class).unwrap();
            assert_eq!(
                report.files.keys().collect::<Vec<_>>(),
                [expected],
                "{sources}"
            );
        }
    }

    #[test]
    fn test_parse_malformed_input_returns_error() {
        for input in [
            "",
            "<report/>",
            "<coverage>",
            "<coverage></packages></coverage>",
            "<coverage><class/></coverage>",
            "<coverage><line number=\"1\" hits=\"1\"/></coverage>",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
        for conditions in ["", "50%", "(2/1)", "(a/b)"] {
            assert!(parse_conditions(conditions).is_err(), "{conditions}");
        }
    }

    #[test]
    fn test_write_then_parse_returns_same_report() {
        let mut file = FileCoverage::default();
        file.add_line(1, 2);
        file.add_line(2, 0);
        file.add_function("f<\"a\", b>", 1, 2);
        file.add_branch_counts(
            1,
            BranchCounts {
                covered: 1,
                total: 2,
            },
        );
        let mut report = Report::default();
        report.add_file("src/a & b.rs", file.clone());
        report.add_file("c.rs", file);
        let mut out = Vec::new();
        write(&report, &mut out).unwrap();
        assert_eq!(parse(str::from_utf8(&out).unwrap()), Ok(report));
    }
}

//! Totals of each file of a report, for humans and scripts.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::str::FromStr;

use serde::Serialize;

use crate::{Counter, Error, Report, Summary};

const HEADER: [&str; 4] = ["File", "Lines", "Functions", "Branches"];

/// How to present the totals of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SummaryFormat {
    /// Aligned columns.
    Text,
    /// Markdown table.
    Markdown,
    /// JSON object.
    Json,
}

impl SummaryFormat {
    /// Writes the totals of each file, sorted by path, then those of the whole report.
    ///
    /// # Examples
    ///
    /// ```
    /// use code_blancket::{Format, SummaryFormat};
    ///
    /// let report = Format::Lcov.parse("SF:a.rs\nDA:1,1\nDA:2,0\nend_of_record\n")?;
    /// let mut out = Vec::new();
    /// SummaryFormat::Markdown.write(&report, &mut out)?;
    /// assert!(String::from_utf8(out)?.contains("| `a.rs` | 50.00% (1/2) | - | - |"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn write(self, report: &Report, out: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Text => write_text(report, out),
            Self::Markdown => write_markdown(report, out),
            Self::Json => write_json(report, out),
        }
    }
}

impl FromStr for SummaryFormat {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "text" => Ok(Self::Text),
            "markdown" => Ok(Self::Markdown),
            "json" => Ok(Self::Json),
            _ => Err(Error::UnknownFormat(name.to_owned())),
        }
    }
}

/// Multiplies before dividing, so that 57 out of 100 is exactly 57.
fn percent(counter: Counter) -> Option<f64> {
    (counter.total > 0).then(|| 100.0 * counter.covered as f64 / counter.total as f64)
}

fn cells(summary: Summary) -> [String; 3] {
    [summary.lines, summary.functions, summary.branches].map(|counter| {
        percent(counter).map_or_else(
            || "-".to_owned(),
            |percent| format!("{percent:.2}% ({}/{})", counter.covered, counter.total),
        )
    })
}

fn write_text(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let row = |name: &str, summary| {
        let [lines, functions, branches] = cells(summary);
        [name.to_owned(), lines, functions, branches]
    };
    let mut rows = vec![HEADER.map(str::to_owned)];
    rows.extend(
        report
            .files
            .iter()
            .map(|(path, file)| row(path, file.summary())),
    );
    rows.push(row("Total", report.summary()));

    let mut widths = [0; 4];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = cell.chars().count().max(*width);
        }
    }
    let [w0, w1, w2, w3] = widths;
    for [name, lines, functions, branches] in &rows {
        writeln!(
            out,
            "{name:<w0$}  {lines:>w1$}  {functions:>w2$}  {branches:>w3$}"
        )?;
    }
    Ok(())
}

fn write_markdown(report: &Report, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "| {} |", HEADER.join(" | "))?;
    writeln!(out, "| :--- | ---: | ---: | ---: |")?;
    for (path, file) in &report.files {
        let cells = cells(file.summary()).join(" | ");
        writeln!(out, "| {} | {cells} |", markdown_code(path))?;
    }
    let cells = cells(report.summary()).map(|cell| format!("**{cell}**"));
    writeln!(out, "| **Total** | {} |", cells.join(" | "))
}

/// Code span that is safe in a table, where `|` must be escaped even in code.
fn markdown_code(text: &str) -> String {
    let text = text.replace(['\n', '\r'], " ").replace('|', r"\|");
    // The delimiter must be longer than any run of backticks in the text.
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let space = if longest > 0 { " " } else { "" };
    format!("{fence}{space}{text}{space}{fence}")
}

#[derive(Serialize)]
struct Json<'a> {
    total: JsonSummary,
    files: BTreeMap<&'a str, JsonSummary>,
}

#[derive(Serialize)]
struct JsonSummary {
    lines: JsonCounter,
    functions: JsonCounter,
    branches: JsonCounter,
}

#[derive(Serialize)]
struct JsonCounter {
    covered: u64,
    total: u64,
    /// Not rounded; null when there is nothing to cover.
    percent: Option<f64>,
}

impl From<Summary> for JsonSummary {
    fn from(summary: Summary) -> Self {
        Self {
            lines: summary.lines.into(),
            functions: summary.functions.into(),
            branches: summary.branches.into(),
        }
    }
}

impl From<Counter> for JsonCounter {
    fn from(counter: Counter) -> Self {
        Self {
            covered: counter.covered,
            total: counter.total,
            percent: percent(counter),
        }
    }
}

fn write_json(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let json = Json {
        total: report.summary().into(),
        files: report
            .files
            .iter()
            .map(|(path, file)| (path.as_str(), file.summary().into()))
            .collect(),
    };
    serde_json::to_writer_pretty(&mut *out, &json)?;
    writeln!(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BranchCounts, FileCoverage};

    fn report() -> Report {
        let mut a = FileCoverage::default();
        a.add_line(1, 1);
        a.add_line(2, 0);
        a.add_line(3, 4);
        a.add_function("f", 1, 1);
        let mut b = FileCoverage::default();
        b.add_line(1, 0);
        b.add_branch_counts(
            1,
            BranchCounts {
                covered: 1,
                total: 4,
            },
        );
        let mut report = Report::default();
        report.add_file("src/a.rs", a);
        report.add_file("b.rs", b);
        report
    }

    fn written(format: SummaryFormat, report: &Report) -> String {
        let mut out = Vec::new();
        format.write(report, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn test_write_text_aligns_columns() {
        assert_eq!(
            written(SummaryFormat::Text, &report()),
            "\
File             Lines      Functions      Branches
b.rs       0.00% (0/1)              -  25.00% (1/4)
src/a.rs  66.67% (2/3)  100.00% (1/1)             -
Total     50.00% (2/4)  100.00% (1/1)  25.00% (1/4)
"
        );
    }

    #[test]
    fn test_write_markdown_returns_table() {
        assert_eq!(
            written(SummaryFormat::Markdown, &report()),
            "\
| File | Lines | Functions | Branches |
| :--- | ---: | ---: | ---: |
| `b.rs` | 0.00% (0/1) | - | 25.00% (1/4) |
| `src/a.rs` | 66.67% (2/3) | 100.00% (1/1) | - |
| **Total** | **50.00% (2/4)** | **100.00% (1/1)** | **25.00% (1/4)** |
"
        );
    }

    #[test]
    fn test_markdown_code_escapes_special_characters() {
        for (input, expected) in [
            ("__init__.py", "`__init__.py`"),
            ("a|b", r"`a\|b`"),
            ("a`b``c", "``` a`b``c ```"),
            ("a\nb", "`a b`"),
        ] {
            assert_eq!(markdown_code(input), expected);
        }
    }

    #[test]
    fn test_write_json_returns_counts_and_percents() {
        let json: serde_json::Value =
            serde_json::from_str(&written(SummaryFormat::Json, &report())).unwrap();
        assert_eq!(
            json["total"],
            serde_json::json!({
                "lines": {"covered": 2, "total": 4, "percent": 50.0},
                "functions": {"covered": 1, "total": 1, "percent": 100.0},
                "branches": {"covered": 1, "total": 4, "percent": 25.0},
            })
        );
        assert_eq!(json["files"]["src/a.rs"]["lines"]["covered"], 2);
        assert!(json["files"]["src/a.rs"]["branches"]["percent"].is_null());
    }

    #[test]
    fn test_write_empty_report_has_only_total() {
        let report = Report::default();
        assert_eq!(written(SummaryFormat::Text, &report).lines().count(), 2);
        assert_eq!(written(SummaryFormat::Markdown, &report).lines().count(), 3);
        assert!(written(SummaryFormat::Json, &report).contains("\"files\": {}"));
    }

    #[test]
    fn test_percent_is_exact_for_whole_numbers() {
        for covered in 0..=100 {
            let counter = Counter {
                covered,
                total: 100,
            };
            assert_eq!(percent(counter), Some(covered as f64));
        }
    }

    #[test]
    fn test_from_str_unknown_name_returns_error() {
        assert_eq!("json".parse(), Ok(SummaryFormat::Json));
        assert_eq!(
            "lcov".parse::<SummaryFormat>(),
            Err(Error::UnknownFormat("lcov".into()))
        );
    }
}

//! LCOV tracefiles.
//!
//! The `LF`, `LH`, `FNF`, `FNH`, `BRF` and `BRH` totals are ignored when reading, because some
//! tools write wrong values, and computed again when writing.

use std::collections::BTreeMap;
use std::io::{self, Write};

use super::{Format, parse_hits, parse_line_number};
use crate::{BranchId, Counter, Error, FileCoverage, LineBranches, Report};

/// Record of one source file being read.
#[derive(Default)]
struct Section {
    path: String,
    coverage: FileCoverage,
    /// `FN` lines by function name, and `FNDA` calls by function name.
    declared: BTreeMap<String, u32>,
    calls: BTreeMap<String, u64>,
    /// `FNL` lines by index: LCOV 2.2 and later name functions in `FNA` records.
    indexed: BTreeMap<String, u32>,
}

impl Section {
    fn record(&mut self, kind: &str, value: &str) -> Result<(), String> {
        let malformed = || format!("malformed {kind} record `{value}`");
        match kind {
            "DA" => {
                // An optional checksum follows the hits.
                let mut fields = value.split(',');
                let line = parse_line_number(fields.next().ok_or_else(malformed)?)?;
                let hits = parse_hits(fields.next().ok_or_else(malformed)?)?;
                self.coverage.add_line(line, hits);
            }
            "FN" => {
                let (line, name) = value.split_once(',').ok_or_else(malformed)?;
                // LCOV 2 inserts the last line of the function before its name.
                let name = match name.split_once(',') {
                    Some((end, name)) if end.parse::<u32>().is_ok() => name,
                    _ => name,
                };
                let line = parse_line_number(line)?;
                let declared = self.declared.entry(name.to_owned()).or_insert(line);
                *declared = line.min(*declared);
            }
            "FNDA" => {
                let (hits, name) = value.split_once(',').ok_or_else(malformed)?;
                let calls = self.calls.entry(name.to_owned()).or_default();
                *calls = calls.saturating_add(parse_hits(hits)?);
            }
            "FNL" => {
                let mut fields = value.split(',');
                let index = fields.next().ok_or_else(malformed)?;
                let line = parse_line_number(fields.next().ok_or_else(malformed)?)?;
                self.indexed.insert(index.to_owned(), line);
            }
            "FNA" => {
                let mut fields = value.splitn(3, ',');
                let index = fields.next().ok_or_else(malformed)?;
                let hits = parse_hits(fields.next().ok_or_else(malformed)?)?;
                let name = fields.next().ok_or_else(malformed)?;
                let line = self.indexed.get(index).ok_or_else(malformed)?;
                self.coverage.add_function(name, *line, hits);
            }
            "BRDA" => {
                // The branch may be an expression that contains commas.
                let (rest, taken) = value.rsplit_once(',').ok_or_else(malformed)?;
                let (line, rest) = rest.split_once(',').ok_or_else(malformed)?;
                let (block, branch) = rest.split_once(',').ok_or_else(malformed)?;
                let id = BranchId {
                    block: block.to_owned(),
                    branch: branch.to_owned(),
                };
                let taken = if taken == "-" {
                    None
                } else {
                    Some(parse_hits(taken)?)
                };
                self.coverage
                    .add_branch(parse_line_number(line)?, id, taken);
            }
            _ => {}
        }
        Ok(())
    }

    fn finish(mut self, report: &mut Report) {
        for (name, line) in self.declared {
            let hits = self.calls.get(&name).copied().unwrap_or_default();
            self.coverage.add_function(name, line, hits);
        }
        report.add_file(self.path, self.coverage);
    }
}

/// Reads a tracefile.
pub(super) fn parse(input: &str) -> Result<Report, Error> {
    let mut report = Report::default();
    let mut section: Option<Section> = None;
    for (index, line) in input.lines().enumerate() {
        let line = line.trim_end();
        let fail = |message: String| Format::Lcov.error(Some(index + 1), message);
        if line == "end_of_record" {
            section
                .take()
                .ok_or_else(|| fail("end_of_record without SF".into()))?
                .finish(&mut report);
        } else if let Some(path) = line.strip_prefix("SF:") {
            if section.is_some() {
                return Err(fail(
                    "SF before the end_of_record of the previous file".into(),
                ));
            }
            section = Some(Section {
                path: path.to_owned(),
                ..Section::default()
            });
        } else if line.is_empty() || line.starts_with('#') {
        } else {
            let (kind, value) = line
                .split_once(':')
                .ok_or_else(|| fail(format!("unexpected `{line}`")))?;
            match &mut section {
                Some(section) => section.record(kind, value).map_err(fail)?,
                None if kind == "TN" => {}
                None => return Err(fail(format!("{kind} record outside of a file"))),
            }
        }
    }
    match section {
        Some(section) => Err(Format::Lcov.error(
            None,
            format!(
                "missing end_of_record for `{}`, truncated file?",
                section.path
            ),
        )),
        None => Ok(report),
    }
}

/// Writes a tracefile.
pub(super) fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    report
        .files
        .iter()
        .try_for_each(|(path, file)| write_file(out, path, file))
}

fn write_file(out: &mut impl Write, path: &str, file: &FileCoverage) -> io::Result<()> {
    let summary = file.summary();
    writeln!(out, "TN:\nSF:{path}")?;
    for (name, function) in &file.functions {
        writeln!(out, "FN:{},{name}", function.line)?;
    }
    for (name, function) in &file.functions {
        writeln!(out, "FNDA:{},{name}", function.hits)?;
    }
    write_totals(out, "FN", summary.functions)?;
    for (line, branches) in &file.branches {
        write_branches(out, *line, branches)?;
    }
    write_totals(out, "BR", summary.branches)?;
    for (line, hits) in &file.lines {
        writeln!(out, "DA:{line},{hits}")?;
    }
    write_totals(out, "L", summary.lines)?;
    writeln!(out, "end_of_record")
}

fn write_totals(out: &mut impl Write, prefix: &str, counter: Counter) -> io::Result<()> {
    writeln!(
        out,
        "{prefix}F:{}\n{prefix}H:{}",
        counter.total, counter.covered
    )
}

fn write_branches(out: &mut impl Write, line: u32, branches: &LineBranches) -> io::Result<()> {
    let counts = branches.counts();
    if branches.exact_counts() == counts {
        for (id, taken) in &branches.exact {
            let taken = taken.map_or_else(|| "-".to_owned(), |t| t.to_string());
            writeln!(out, "BRDA:{line},{},{},{taken}", id.block, id.branch)?;
        }
    } else {
        // Only the counts are reliable: number the branches, covered ones first.
        for index in 0..counts.total {
            writeln!(
                out,
                "BRDA:{line},0,{index},{}",
                u8::from(index < counts.covered)
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BranchCounts, Function};

    fn written(report: &Report) -> String {
        let mut out = Vec::new();
        write(report, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn file(body: &str) -> FileCoverage {
        parse(&format!("SF:a\n{body}\nend_of_record\n"))
            .unwrap()
            .files
            .remove("a")
            .unwrap()
    }

    #[test]
    fn test_parse_ignores_wrong_totals() {
        let summary = file("DA:1,1\nDA:2,0\nLF:99\nLH:98\nBRF:7\nBRH:7\nFNF:5\nFNH:5").summary();
        assert_eq!(
            summary.lines,
            Counter {
                covered: 1,
                total: 2
            }
        );
        assert_eq!(summary.branches, Counter::default());
        assert_eq!(summary.functions, Counter::default());
    }

    #[test]
    fn test_parse_line_accepts_checksum_and_crlf() {
        assert_eq!(
            file("DA:1,3,abc==\r\nDA:1,1\r").lines,
            BTreeMap::from([(1, 4)])
        );
    }

    #[test]
    fn test_parse_function_supports_every_syntax() {
        let file = file(
            "FN:3,f(int, int)\nFN:7,9,g\nFNDA:2,f(int, int)\nFN:12,never\nFNL:0,20,25\nFNA:0,4,h<a,b>",
        );
        assert_eq!(
            file.functions,
            BTreeMap::from([
                ("f(int, int)".into(), Function { line: 3, hits: 2 }),
                ("g".into(), Function { line: 7, hits: 0 }),
                ("never".into(), Function { line: 12, hits: 0 }),
                ("h<a,b>".into(), Function { line: 20, hits: 4 }),
            ])
        );
    }

    #[test]
    fn test_parse_branch_accepts_expressions_and_dash() {
        let file = file("BRDA:1,0,f(a, b),2\nBRDA:1,0,1,-");
        let id = |branch: &str| BranchId {
            block: "0".into(),
            branch: branch.into(),
        };
        assert_eq!(
            file.branches[&1].exact,
            BTreeMap::from([(id("f(a, b)"), Some(2)), (id("1"), None)])
        );
    }

    #[test]
    fn test_parse_repeated_file_merges_sections() {
        let report =
            parse("TN:a\nSF:a\nDA:1,1\nend_of_record\nTN:b\nSF:a\nDA:1,2\nDA:2,0\nend_of_record\n")
                .unwrap();
        assert_eq!(report.files["a"].lines, BTreeMap::from([(1, 3), (2, 0)]));
    }

    #[test]
    fn test_parse_malformed_input_returns_line() {
        for (input, expected) in [
            ("DA:1,1\n", Some(1)),
            ("SF:a\nDA:x,1\n", Some(2)),
            ("SF:a\nDA:1\n", Some(2)),
            ("SF:a\nFNA:0,1,f\n", Some(2)),
            ("SF:a\ngarbage\n", Some(2)),
            ("SF:a\nSF:b\n", Some(2)),
            ("end_of_record\n", Some(1)),
            ("SF:a\nDA:1,1\n", None),
        ] {
            let Err(Error::Parse { line, .. }) = parse(input) else {
                panic!("{input:?} should be rejected");
            };
            assert_eq!(line, expected, "{input:?}");
        }
    }

    #[test]
    fn test_write_then_parse_returns_same_report() {
        let input = "TN:\nSF:a\nFN:1,f\nFNDA:2,f\nFNF:1\nFNH:1\nBRDA:1,0,0,2\nBRDA:1,0,1,-\n\
                     BRF:2\nBRH:1\nDA:1,2\nDA:2,0\nLF:2\nLH:1\nend_of_record\n";
        assert_eq!(written(&parse(input).unwrap()), input);
    }

    #[test]
    fn test_write_counted_branches_numbers_them() {
        let mut file = FileCoverage::default();
        file.add_branch_counts(
            4,
            BranchCounts {
                covered: 1,
                total: 2,
            },
        );
        let mut report = Report::default();
        report.add_file("a", file);
        assert!(written(&report).contains("BRDA:4,0,0,1\nBRDA:4,0,1,0\nBRF:2\nBRH:1\n"));
    }
}

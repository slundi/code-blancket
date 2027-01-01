//! Slipcover JSON reports, also suitable for the JSON reports of coverage.py.
//!
//! They only tell whether a line was executed: a covered line has one hit.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::Format;
use crate::{BranchId, Error, FileCoverage, Report};

#[derive(Deserialize)]
struct Json {
    files: BTreeMap<String, File>,
}

#[derive(Deserialize)]
struct File {
    executed_lines: Vec<u32>,
    missing_lines: Vec<u32>,
    /// Jumps from a line to another one. Absent unless branch coverage is enabled.
    #[serde(default)]
    executed_branches: Vec<(u32, i64)>,
    #[serde(default)]
    missing_branches: Vec<(u32, i64)>,
}

/// Reads a report.
pub(super) fn parse(input: &str) -> Result<Report, Error> {
    let json: Json =
        serde_json::from_str(input).map_err(|e| Format::Slipcover.error(None, e.to_string()))?;
    let mut report = Report::default();
    for (path, file) in json.files {
        report.add_file(path, file.into());
    }
    Ok(report)
}

impl From<File> for FileCoverage {
    fn from(file: File) -> Self {
        let mut coverage = Self::default();
        let executed: BTreeSet<u32> = file.executed_lines.into_iter().collect();
        for line in file.missing_lines {
            coverage.add_line(line, 0);
        }
        let id = |target: i64| BranchId {
            block: "0".into(),
            branch: target.to_string(),
        };
        for (line, target) in file.executed_branches {
            coverage.add_branch(line, id(target), Some(1));
        }
        for (line, target) in file.missing_branches {
            coverage.add_branch(line, id(target), executed.contains(&line).then_some(0));
        }
        for line in executed {
            coverage.add_line(line, 1);
        }
        coverage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Counter;

    #[test]
    fn test_parse_reads_lines_and_branches() {
        let report = parse(
            r#"{"meta": {"software": "slipcover"}, "files": {"a.py": {
            "executed_lines": [1, 2], "missing_lines": [4, 5],
            "executed_branches": [[2, 0]], "missing_branches": [[2, 4], [4, 5]],
            "summary": {"covered_lines": 99}}}, "summary": {}}"#,
        )
        .unwrap();
        let file = &report.files["a.py"];
        assert_eq!(file.lines, BTreeMap::from([(1, 1), (2, 1), (4, 0), (5, 0)]));
        assert_eq!(
            file.summary().branches,
            Counter {
                covered: 1,
                total: 3
            }
        );
        assert!(file.branches[&4].exact.values().all(Option::is_none));
    }

    #[test]
    fn test_parse_without_branches_has_none() {
        let report =
            parse(r#"{"files": {"a.py": {"executed_lines": [1], "missing_lines": []}}}"#).unwrap();
        assert!(report.files["a.py"].branches.is_empty());
    }

    #[test]
    fn test_parse_other_json_returns_error() {
        assert!(parse("{}").is_err());
        assert!(parse("{\"files\": {\"a\": {}}}").is_err());
    }
}

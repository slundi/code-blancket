//! Go cover profiles, written by `go test -coverprofile`.
//!
//! Each record counts the executions of a block of statements:
//! `import/path/file.go:startLine.startColumn,endLine.endColumn statements count`.
//! There is no function nor branch.

use std::collections::BTreeMap;

use super::{Format, parse_hits, parse_line_number};
use crate::{Error, FileCoverage, Report};

/// Start and end of a block. Columns are kept to tell apart the blocks of a line.
type Block = ((u32, u32), (u32, u32));

struct Record<'a> {
    path: &'a str,
    block: Block,
    statements: u32,
    hits: u64,
}

/// Reads a profile.
pub(super) fn parse(input: &str) -> Result<Report, Error> {
    let mut files: BTreeMap<&str, BTreeMap<Block, u64>> = BTreeMap::new();
    // In `set` mode, counts are only 0 or 1.
    let mut is_set = None;
    for (index, line) in input.lines().enumerate() {
        let line = line.trim_end();
        let fail = |message: String| Format::Go.error(Some(index + 1), message);
        if line.is_empty() {
            continue;
        }
        // There are several mode lines when profiles were concatenated.
        if let Some(mode) = line.strip_prefix("mode:") {
            is_set = match mode.trim() {
                "set" => Some(true),
                "count" | "atomic" => Some(false),
                mode => return Err(fail(format!("unknown mode `{mode}`"))),
            };
            continue;
        }
        let is_set = is_set.ok_or_else(|| fail("missing mode line".into()))?;
        let record = parse_record(line).map_err(fail)?;
        let blocks = files.entry(record.path).or_default();
        // Empty blocks are never counted as executed, so they would always look missed.
        if record.statements > 0 {
            // With `-coverpkg`, a block is repeated for each tested package.
            let hits = blocks.entry(record.block).or_default();
            *hits = if is_set {
                record.hits.max(*hits)
            } else {
                record.hits.saturating_add(*hits)
            };
        }
    }
    if is_set.is_none() {
        return Err(Format::Go.error(None, "missing mode line"));
    }

    let mut report = Report::default();
    for (path, blocks) in files {
        report.add_file(path, line_coverage(blocks));
    }
    Ok(report)
}

/// Converts blocks to lines. Blocks that touch the same line are parts of it, not other executions,
/// so their hits are not added: `if x {` is covered even if its body, which starts there, is not.
fn line_coverage(blocks: BTreeMap<Block, u64>) -> FileCoverage {
    let mut lines: BTreeMap<u32, u64> = BTreeMap::new();
    for (((first, _), (last, _)), hits) in blocks {
        for line in first..=last {
            let current = lines.entry(line).or_default();
            *current = hits.max(*current);
        }
    }
    FileCoverage {
        lines,
        ..FileCoverage::default()
    }
}

fn parse_record(line: &str) -> Result<Record<'_>, String> {
    let unexpected = || format!("unexpected `{line}`");
    let (path, rest) = line.rsplit_once(':').ok_or_else(unexpected)?;
    let mut fields = rest.split(' ');
    let (Some(range), Some(statements), Some(hits), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(unexpected());
    };
    let (start, end) = range.split_once(',').ok_or_else(unexpected)?;
    let block = (parse_position(start)?, parse_position(end)?);
    if path.is_empty() || block.0 > block.1 {
        return Err(unexpected());
    }
    Ok(Record {
        path,
        block,
        statements: statements
            .parse()
            .map_err(|_| format!("invalid statement count `{statements}`"))?,
        hits: parse_hits(hits)?,
    })
}

/// Parses `line.column`.
fn parse_position(value: &str) -> Result<(u32, u32), String> {
    let (line, column) = value
        .split_once('.')
        .ok_or_else(|| format!("invalid position `{value}`"))?;
    let column = column
        .parse()
        .map_err(|_| format!("invalid column `{column}`"))?;
    Ok((parse_line_number(line)?, column))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(input: &str) -> BTreeMap<u32, u64> {
        parse(input).unwrap().files["m/a.go"].lines.clone()
    }

    #[test]
    fn test_parse_expands_blocks_to_lines() {
        // 3: func f(x int) int {
        // 4:     if x > 0 {
        // 5:         return 1
        // 6:     }
        // 7:     return 0
        // 8: }
        let report = parse(
            "mode: count\nm/a.go:3.19,4.11 1 4\nm/a.go:4.11,6.3 1 0\nm/a.go:7.2,7.10 1 4\n\
             m/b.go:1.1,1.9 1 1\n",
        )
        .unwrap();
        let file = &report.files["m/a.go"];
        assert_eq!(
            file.lines,
            BTreeMap::from([(3, 4), (4, 4), (5, 0), (6, 0), (7, 4)])
        );
        assert!(file.functions.is_empty() && file.branches.is_empty());
        assert!(report.files.contains_key("m/b.go"));
    }

    #[test]
    fn test_parse_repeated_blocks_depends_on_mode() {
        let blocks = "m/a.go:1.1,1.9 1 1\nm/a.go:1.1,1.9 1 0\nm/a.go:1.1,1.9 1 1\n";
        for (mode, hits) in [("set", 1), ("count", 2), ("atomic", 2)] {
            assert_eq!(
                lines(&format!("mode: {mode}\n{blocks}")),
                BTreeMap::from([(1, hits)]),
                "{mode}"
            );
        }
    }

    #[test]
    fn test_parse_accepts_concatenated_profiles() {
        let profile = "mode: count\r\nm/a.go:1.1,1.9 1 2\r\n";
        assert_eq!(lines(&profile.repeat(2)), BTreeMap::from([(1, 4)]));
    }

    #[test]
    fn test_parse_ignores_empty_blocks() {
        let report = parse("mode: set\nm/a.go:3.11,3.12 0 0\n").unwrap();
        assert!(report.files["m/a.go"].lines.is_empty());
    }

    #[test]
    fn test_parse_accepts_colons_and_spaces_in_path() {
        let report = parse("mode: set\nC:/my app/a.go:1.1,1.9 1 1\n").unwrap();
        assert!(report.files.contains_key("C:/my app/a.go"));
    }

    #[test]
    fn test_parse_without_blocks_returns_empty_report() {
        assert_eq!(parse("mode: set\n"), Ok(Report::default()));
    }

    #[test]
    fn test_parse_invalid_input_returns_line() {
        for (input, expected) in [
            ("", None),
            ("m/a.go:1.1,1.9 1 1", Some(1)),
            ("mode: fast\n", Some(1)),
            ("mode: set\nhello", Some(2)),
            ("mode: set\nm/a.go:1.1,1.9 1", Some(2)),
            ("mode: set\nm/a.go:1.1,1.9 1 1 1", Some(2)),
            ("mode: set\nm/a.go:1,1.9 1 1", Some(2)),
            ("mode: set\nm/a.go:2.1,1.9 1 1", Some(2)),
            ("mode: set\nm/a.go:1.1,1.9 x 1", Some(2)),
            ("mode: set\n\nm/a.go:1.1,1.9 1 x", Some(3)),
        ] {
            let Err(Error::Parse { line, .. }) = parse(input) else {
                panic!("{input:?} should be rejected");
            };
            assert_eq!(line, expected, "{input:?}");
        }
    }
}

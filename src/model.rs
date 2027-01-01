//! Format-independent intermediate representation of a coverage report.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ops::AddAssign;

/// Coverage of a set of source files, indexed by path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Coverage of each file.
    pub files: BTreeMap<String, FileCoverage>,
}

impl Report {
    /// Adds the coverage of a file, merging it with what is already known about this path.
    pub fn add_file(&mut self, path: impl Into<String>, coverage: FileCoverage) {
        match self.files.entry(path.into()) {
            // Merging into an empty entry would rebuild every map, which is slow on large reports.
            Entry::Vacant(entry) => {
                entry.insert(coverage);
            }
            Entry::Occupied(mut entry) => entry.get_mut().merge(coverage),
        }
    }

    /// Merges another report into this one. The order of merges does not change the result.
    pub fn merge(&mut self, other: Self) {
        for (path, coverage) in other.files {
            self.add_file(path, coverage);
        }
    }

    /// Rewrites every path. Files that end up with the same path are merged.
    #[must_use]
    pub fn map_paths(self, rewrite: impl Fn(&str) -> String) -> Self {
        let mut report = Self::default();
        for (path, coverage) in self.files {
            report.add_file(rewrite(&path), coverage);
        }
        report
    }

    /// Computes the totals of all the files.
    #[must_use]
    pub fn summary(&self) -> Summary {
        let mut total = Summary::default();
        for file in self.files.values() {
            total += file.summary();
        }
        total
    }
}

/// Coverage of one source file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileCoverage {
    /// Hits of each executable line.
    pub lines: BTreeMap<u32, u64>,
    /// Functions by name.
    pub functions: BTreeMap<String, Function>,
    /// Branches of each line that has some.
    pub branches: BTreeMap<u32, LineBranches>,
}

impl FileCoverage {
    /// Adds hits to a line, declaring it executable.
    pub fn add_line(&mut self, line: u32, hits: u64) {
        let total = self.lines.entry(line).or_default();
        *total = total.saturating_add(hits);
    }

    /// Adds hits to a function. The smallest line is kept when it is declared several times.
    pub fn add_function(&mut self, name: impl Into<String>, line: u32, hits: u64) {
        let function = self
            .functions
            .entry(name.into())
            .or_insert(Function { line, hits: 0 });
        function.line = function.line.min(line);
        function.hits = function.hits.saturating_add(hits);
    }

    /// Adds an identified branch; `taken` is `None` when its condition was never evaluated.
    pub fn add_branch(&mut self, line: u32, id: BranchId, taken: Option<u64>) {
        let current = self
            .branches
            .entry(line)
            .or_default()
            .exact
            .entry(id)
            .or_default();
        *current = match (*current, taken) {
            (Some(a), Some(b)) => Some(a.saturating_add(b)),
            (a, b) => a.or(b),
        };
    }

    /// Adds branches for which only the number of covered ones is known.
    pub fn add_branch_counts(&mut self, line: u32, counts: BranchCounts) {
        let current = &mut self.branches.entry(line).or_default().counted;
        *current = current.at_least(counts);
    }

    /// Merges the coverage of the same file coming from another run.
    pub fn merge(&mut self, other: Self) {
        for (line, hits) in other.lines {
            self.add_line(line, hits);
        }
        for (name, function) in other.functions {
            self.add_function(name, function.line, function.hits);
        }
        for (line, branches) in other.branches {
            self.add_branch_counts(line, branches.counted);
            for (id, taken) in branches.exact {
                self.add_branch(line, id, taken);
            }
        }
    }

    /// Computes the totals of this file.
    #[must_use]
    pub fn summary(&self) -> Summary {
        let mut branches = Counter::default();
        for line in self.branches.values() {
            let counts = line.counts();
            branches += Counter {
                covered: counts.covered.into(),
                total: counts.total.into(),
            };
        }
        Summary {
            lines: Counter::from_hits(self.lines.values().copied()),
            functions: Counter::from_hits(self.functions.values().map(|f| f.hits)),
            branches,
        }
    }
}

/// A function or method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    /// Line where the function starts.
    pub line: u32,
    /// Number of calls.
    pub hits: u64,
}

/// Identifies a branch within its line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BranchId {
    /// Group of the branch.
    pub block: String,
    /// Name of the branch in its group, usually a number.
    pub branch: String,
}

/// Branches of one line.
///
/// Some formats identify each branch while others only give "1 of 2 covered". Both kinds of data
/// are kept side by side: turning counts into made-up identities would make a merge claim that
/// branches are covered when nothing proves it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineBranches {
    /// Identified branches with the number of times each was taken.
    pub exact: BTreeMap<BranchId, Option<u64>>,
    /// Best known counts from the formats that do not identify branches.
    pub counted: BranchCounts,
}

impl LineBranches {
    /// Counts the branches. It is a lower bound when reports without identities were merged,
    /// since there is no way to know if they covered the same branches.
    #[must_use]
    pub fn counts(&self) -> BranchCounts {
        self.exact_counts().at_least(self.counted)
    }

    /// Counts the identified branches only.
    pub(crate) fn exact_counts(&self) -> BranchCounts {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        BranchCounts {
            covered: count(
                self.exact
                    .values()
                    .filter(|t| t.is_some_and(|t| t > 0))
                    .count(),
            ),
            total: count(self.exact.len()),
        }
    }
}

/// Number of branches of a line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BranchCounts {
    /// Branches taken at least once.
    pub covered: u32,
    /// All the branches.
    pub total: u32,
}

impl BranchCounts {
    fn at_least(self, other: Self) -> Self {
        Self {
            covered: self.covered.max(other.covered),
            total: self.total.max(other.total),
        }
    }
}

/// Totals of a file or of a report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    /// Executable lines.
    pub lines: Counter,
    /// Functions.
    pub functions: Counter,
    /// Branches.
    pub branches: Counter,
}

impl AddAssign for Summary {
    fn add_assign(&mut self, other: Self) {
        self.lines += other.lines;
        self.functions += other.functions;
        self.branches += other.branches;
    }
}

/// How many items are covered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counter {
    /// Covered items.
    pub covered: u64,
    /// All the items.
    pub total: u64,
}

impl Counter {
    fn from_hits(hits: impl Iterator<Item = u64>) -> Self {
        let mut counter = Self::default();
        for hits in hits {
            counter += Self {
                covered: u64::from(hits > 0),
                total: 1,
            };
        }
        counter
    }

    /// Covered ratio between 0 and 1, or `None` when there is nothing to cover.
    #[must_use]
    pub fn ratio(self) -> Option<f64> {
        (self.total > 0).then(|| self.covered as f64 / self.total as f64)
    }
}

impl AddAssign for Counter {
    fn add_assign(&mut self, other: Self) {
        self.covered += other.covered;
        self.total += other.total;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(branch: &str) -> BranchId {
        BranchId {
            block: "0".into(),
            branch: branch.into(),
        }
    }

    fn exact(taken: [Option<u64>; 2]) -> FileCoverage {
        let mut file = FileCoverage::default();
        file.add_branch(1, id("0"), taken[0]);
        file.add_branch(1, id("1"), taken[1]);
        file
    }

    fn counted(covered: u32, total: u32) -> FileCoverage {
        let mut file = FileCoverage::default();
        file.add_branch_counts(1, BranchCounts { covered, total });
        file
    }

    fn merged(files: &[&FileCoverage]) -> FileCoverage {
        let mut result = FileCoverage::default();
        for file in files {
            result.merge((*file).clone());
        }
        result
    }

    #[test]
    fn test_add_line_sums_hits_without_overflow() {
        let mut file = FileCoverage::default();
        file.add_line(1, u64::MAX);
        file.add_line(1, 1);
        assert_eq!(file.lines[&1], u64::MAX);
    }

    #[test]
    fn test_add_function_sums_hits_and_keeps_first_line() {
        let mut file = FileCoverage::default();
        file.add_function("f", 9, 1);
        file.add_function("f", 4, 2);
        assert_eq!(file.functions["f"], Function { line: 4, hits: 3 });
    }

    #[test]
    fn test_add_branch_keeps_never_evaluated_apart_from_zero() {
        assert_eq!(
            merged(&[&exact([None, None]), &exact([None, Some(0)])]),
            exact([None, Some(0)])
        );
    }

    #[test]
    fn test_merge_exact_branches_unites_them() {
        let file = merged(&[&exact([Some(1), Some(0)]), &exact([Some(0), Some(1)])]);
        assert_eq!(
            file.summary().branches,
            Counter {
                covered: 2,
                total: 2
            }
        );
    }

    #[test]
    fn test_merge_counted_branches_does_not_overestimate() {
        for other in [counted(1, 2), exact([Some(0), Some(1)])] {
            let file = merged(&[&counted(1, 2), &other]);
            assert_eq!(
                file.summary().branches,
                Counter {
                    covered: 1,
                    total: 2
                }
            );
        }
    }

    #[test]
    fn test_merge_mixed_branches_is_order_independent() {
        let (a, b, c) = (
            exact([Some(1), None]),
            counted(1, 2),
            exact([None, Some(1)]),
        );
        let expected = merged(&[&a, &b, &c]);
        assert_eq!(expected, merged(&[&c, &b, &a]));
        assert_eq!(expected, merged(&[&b, &merged(&[&a, &c])]));
    }

    #[test]
    fn test_map_paths_merges_colliding_files() {
        let mut file = FileCoverage::default();
        file.add_line(1, 1);
        let mut report = Report::default();
        report.add_file("/x/a", file.clone());
        report.add_file("/y/a", file);

        let report = report.map_paths(|path| path[3..].to_owned());
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files["a"].lines[&1], 2);
        assert_eq!(
            report.summary().lines,
            Counter {
                covered: 1,
                total: 1
            }
        );
    }

    #[test]
    fn test_ratio_without_items_returns_none() {
        assert_eq!(Counter::default().ratio(), None);
        assert_eq!(
            Counter {
                covered: 1,
                total: 4
            }
            .ratio(),
            Some(0.25)
        );
    }
}

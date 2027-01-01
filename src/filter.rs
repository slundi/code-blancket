//! Selection of the files to keep in a report.

use crate::normalize;

/// Selects files by path, with glob patterns.
///
/// - `*` matches any characters except `/`, `?` matches one of them
/// - `**` matches any number of directories
/// - any other character is literal, and case matters
///
/// Patterns start at the root of the project. One that matches a directory selects all its content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathFilter {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl PathFilter {
    /// Keeps files that match this pattern. Without any such pattern, every file is kept.
    pub fn include(&mut self, pattern: &str) {
        self.include.push(normalize(pattern));
    }

    /// Drops files that match this pattern, even if they are also included.
    pub fn exclude(&mut self, pattern: &str) {
        self.exclude.push(normalize(pattern));
    }

    /// Whether a normalized path is kept.
    ///
    /// # Examples
    ///
    /// ```
    /// let mut filter = code_blancket::PathFilter::default();
    /// filter.include("src");
    /// filter.exclude("**/*_test.py");
    /// assert!(filter.keeps("src/app/a.py"));
    /// assert!(!filter.keeps("src/app/a_test.py"));
    /// assert!(!filter.keeps("vendor/b.py"));
    /// ```
    #[must_use]
    pub fn keeps(&self, path: &str) -> bool {
        let matches = |pattern: &String| path_matches(pattern, path);
        (self.include.is_empty() || self.include.iter().any(matches))
            && !self.exclude.iter().any(matches)
    }
}

/// Whether the pattern matches the path or one of its parent directories.
fn path_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    let (mut pattern, mut path) = (pattern.as_slice(), path.as_slice());
    // What follows the last `**`, and where it was last tried. Going back to earlier ones is useless.
    let mut retry = None;
    loop {
        match (pattern, path) {
            ([], _) => return true,
            (["**", after @ ..], _) => {
                pattern = after;
                retry = Some((after, path));
            }
            ([glob, after @ ..], [name, rest @ ..]) if name_matches(glob, name) => {
                (pattern, path) = (after, rest);
            }
            _ => {
                let Some((after, [_, rest @ ..])) = retry else {
                    return false;
                };
                (pattern, path) = (after, rest);
                retry = Some((after, rest));
            }
        }
    }
}

/// Whether the pattern matches a whole path component.
fn name_matches(mut pattern: &str, mut name: &str) -> bool {
    // Same principle as in `path_matches`, for `*`.
    let mut retry = None;
    loop {
        let (mut globs, mut chars) = (pattern.chars(), name.chars());
        match (globs.next(), chars.next()) {
            (None, None) => return true,
            (Some('*'), _) => {
                pattern = globs.as_str();
                retry = Some((pattern, name));
            }
            (Some(glob), Some(char)) if glob == '?' || glob == char => {
                (pattern, name) = (globs.as_str(), chars.as_str());
            }
            _ => {
                let Some((after, tried)) = retry else {
                    return false;
                };
                let mut chars = tried.chars();
                if chars.next().is_none() {
                    return false;
                }
                (pattern, name) = (after, chars.as_str());
                retry = Some((after, name));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_matches_follows_glob_rules() {
        for (pattern, path, expected) in [
            ("src/a.rs", "src/a.rs", true),
            ("src/a.rs", "lib/src/a.rs", false),
            // Directories
            ("src", "src/x/a.rs", true),
            ("src", "src2/a.rs", false),
            ("src/x/a.rs", "src", false),
            ("**/vendor", "a/vendor/b/c.js", true),
            ("**/vendor", "a/vendored/c.js", false),
            // `*` and `?`
            ("*.rs", "a.rs", true),
            ("*.rs", "src/a.rs", false),
            ("src/*_test.*", "src/a_test_test.rs", true),
            ("src/*_test.*", "src/a_tests.rs", false),
            ("a*", "a", true),
            ("?.rs", "é.rs", true),
            ("?.rs", ".rs", false),
            ("a?b", "a/b", false),
            // `**`
            ("**/*.rs", "a.rs", true),
            ("**/*.rs", "x/y/a.rs", true),
            ("src/**/gen/*.rs", "src/gen/x/gen/a.rs", true),
            ("src/**/gen/*.rs", "src/x/a.rs", false),
            ("**/a/**/b", "x/a/y/a/z/b", true),
            ("src/**", "src/x/a.rs", true),
            // Literal characters and absolute paths
            ("app/[id].js", "app/[id].js", true),
            ("/usr/lib", "/usr/lib/a.py", true),
            ("usr/lib", "/usr/lib/a.py", false),
            ("**/lib", "/usr/lib/a.py", true),
        ] {
            assert_eq!(path_matches(pattern, path), expected, "{pattern} {path}");
        }
    }

    #[test]
    fn test_path_matches_many_wildcards_is_fast() {
        let pattern = format!("{}/{}b", ["**", "a"].repeat(30).join("/"), "*a".repeat(30));
        let path = format!("{}/{}", ["a"; 200].join("/"), "a".repeat(200));
        assert!(!path_matches(&pattern, &path));
    }

    #[test]
    fn test_keeps_everything_by_default() {
        assert!(PathFilter::default().keeps("a.rs"));
    }

    #[test]
    fn test_keeps_exclude_wins_over_include() {
        let mut filter = PathFilter::default();
        filter.include("src");
        filter.include("lib");
        filter.exclude("src/gen");
        assert!(filter.keeps("src/a.rs"));
        assert!(filter.keeps("lib/a.rs"));
        assert!(!filter.keeps("src/gen/a.rs"));
        assert!(!filter.keeps("build.rs"));
    }

    #[test]
    fn test_patterns_are_normalized() {
        let mut filter = PathFilter::default();
        filter.exclude(r".\src\gen\");
        assert!(!filter.keeps("src/gen/a.cs"));
    }
}

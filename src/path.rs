//! Path normalization, so that the same file has the same name in every report.

/// Cleans a path without looking at the file system.
///
/// Backslashes become slashes, and `.`, `..` and duplicated separators are resolved.
///
/// # Examples
///
/// ```
/// assert_eq!(code_blancket::normalize(r".\src\gen\..\main.rs"), "src/main.rs");
/// ```
#[must_use]
pub fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => match parts.last() {
                Some(&last) if last != ".." => {
                    parts.pop();
                }
                _ if absolute => {}
                _ => parts.push(part),
            },
            _ => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// Whether a normalized path is absolute, on Unix or on Windows.
pub(crate) fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.as_bytes().get(1) == Some(&b':')
}

/// Joins two normalized paths; an empty directory is the current one.
pub(crate) fn join(dir: &str, path: &str) -> String {
    if dir.is_empty() {
        path.to_owned()
    } else {
        normalize(&format!("{dir}/{path}"))
    }
}

/// Removes a directory from the start of a path, on a component boundary.
fn strip_dir<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(dir)?;
    let rest = if dir.ends_with('/') {
        rest
    } else {
        rest.strip_prefix('/')?
    };
    (!rest.is_empty()).then_some(rest)
}

/// Rewrites the paths of a report: clean, strip a prefix, then remap a directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathNormalizer {
    strip: Vec<String>,
    remap: Vec<(String, String)>,
}

impl PathNormalizer {
    /// Removes this directory from the start of paths. The longest matching one wins.
    pub fn strip(&mut self, dir: &str) {
        let dir = normalize(dir);
        if !dir.is_empty() {
            self.strip.push(dir);
            self.strip.sort_by_key(|dir| std::cmp::Reverse(dir.len()));
        }
    }

    /// Replaces a leading directory by another one. The first matching rule wins.
    pub fn remap(&mut self, from: &str, to: &str) {
        self.remap.push((normalize(from), normalize(to)));
    }

    /// Rewrites one path.
    ///
    /// # Examples
    ///
    /// ```
    /// let mut paths = code_blancket::PathNormalizer::default();
    /// paths.strip("/app");
    /// paths.remap("com/acme", "src/main/java/com/acme");
    /// assert_eq!(paths.apply("/app/src/main.rs"), "src/main.rs");
    /// assert_eq!(paths.apply("com/acme/Foo.java"), "src/main/java/com/acme/Foo.java");
    /// ```
    #[must_use]
    pub fn apply(&self, path: &str) -> String {
        let path = normalize(path);
        let path = self
            .strip
            .iter()
            .find_map(|dir| strip_dir(&path, dir))
            .unwrap_or(&path);
        self.remap
            .iter()
            .find_map(|(from, to)| Some(join(to, strip_dir(path, from)?)))
            .unwrap_or_else(|| path.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_resolves_dots_and_separators() {
        for (input, expected) in [
            ("src/a.rs", "src/a.rs"),
            ("./src//x/../a.rs", "src/a.rs"),
            ("../../a.rs", "../../a.rs"),
            ("/../a.rs", "/a.rs"),
            (r"C:\proj\a.cs", "C:/proj/a.cs"),
        ] {
            assert_eq!(normalize(input), expected, "{input}");
        }
    }

    #[test]
    fn test_apply_strips_longest_prefix_on_component_boundary() {
        let mut paths = PathNormalizer::default();
        paths.strip("/ci");
        paths.strip("/ci/project/");
        assert_eq!(paths.apply("/ci/project/a.py"), "a.py");
        assert_eq!(paths.apply("/ci/project2/a.py"), "project2/a.py");
        assert_eq!(paths.apply("/ci2/a.py"), "/ci2/a.py");
        assert_eq!(paths.apply("/ci/project"), "project");
    }

    #[test]
    fn test_apply_strips_windows_prefix() {
        let mut paths = PathNormalizer::default();
        paths.strip(r"C:\proj");
        assert_eq!(paths.apply(r"C:\proj\src\a.cs"), "src/a.cs");
    }

    #[test]
    fn test_apply_remaps_first_match_after_strip() {
        let mut paths = PathNormalizer::default();
        paths.strip("/app");
        paths.remap("lib", "packages/lib");
        paths.remap("lib/x", "unused");
        paths.remap("old", "");
        assert_eq!(paths.apply("/app/lib/x/a.js"), "packages/lib/x/a.js");
        assert_eq!(paths.apply("old/a.js"), "a.js");
        assert_eq!(paths.apply("library/a.js"), "library/a.js");
    }

    #[test]
    fn test_strip_ignores_empty_directory() {
        let mut paths = PathNormalizer::default();
        paths.strip(".");
        assert_eq!(paths, PathNormalizer::default());
    }
}

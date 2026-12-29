// Copyright 2012-2015 The Rust Project Developers. See the COPYRIGHT
// file at the top-level directory of this distribution and at
// http://rust-lang.org/COPYRIGHT.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

// Adapted from rustc's path_relative_from
// https://github.com/rust-lang/rust/blob/e1d0de82cc40b666b88d4a6d2c9dcbc81d7ed27f/src/librustc_back/rpath.rs#L116-L158

#![cfg_attr(docsrs, feature(doc_cfg))]

use std::path::*;

/// Construct a relative path from a provided base directory path to the provided path.
///
/// The paths are compared lexically: `.` and `..` are resolved without consulting
/// the filesystem, so the result does not account for symbolic links.
///
/// ```rust
/// use pathdiff::diff_paths;
/// use std::path::*;
///
/// assert_eq!(diff_paths("/foo/bar",      "/foo/bar/baz"),  Some("../".into()));
/// assert_eq!(diff_paths("/foo/bar/baz",  "/foo/bar"),      Some("baz".into()));
/// assert_eq!(diff_paths("/foo/bar/quux", "/foo/bar/baz"),  Some("../quux".into()));
/// assert_eq!(diff_paths("/foo/bar/baz",  "/foo/bar/quux"), Some("../baz".into()));
/// assert_eq!(diff_paths("/foo/bar",      "/foo/bar/quux"), Some("../".into()));
///
/// assert_eq!(diff_paths("/foo/bar",      "baz"),           Some("/foo/bar".into()));
/// assert_eq!(diff_paths("/foo/bar",      "/baz"),          Some("../foo/bar".into()));
/// assert_eq!(diff_paths("foo",           "bar"),           Some("../foo".into()));
///
/// assert_eq!(
///     diff_paths(&"/foo/bar/baz", "/foo/bar".to_string()),
///     Some("baz".into())
/// );
/// assert_eq!(
///     diff_paths(Path::new("/foo/bar/baz"), Path::new("/foo/bar").to_path_buf()),
///     Some("baz".into())
/// );
/// ```
pub fn diff_paths<P, B>(path: P, base: B) -> Option<PathBuf>
where
    P: AsRef<Path>,
    B: AsRef<Path>,
{
    let path = path.as_ref();
    let base = base.as_ref();

    if path.is_absolute() != base.is_absolute() {
        return if path.is_absolute() {
            Some(path.to_path_buf())
        } else {
            None
        };
    }

    let target = normalized_components(path);
    let source = normalized_components(base);
    let common = target
        .iter()
        .zip(&source)
        .take_while(|(a, b)| a == b)
        .count();
    let target = &target[common..];
    let source = &source[common..];

    // A target on another drive, or one rooted independently of the base,
    // must supply its own anchor rather than climb out of the base.
    if matches!(
        target.first(),
        Some(Component::Prefix(_) | Component::RootDir)
    ) {
        return Some(path.to_path_buf());
    }

    let mut result = PathBuf::new();
    for part in source {
        // We cannot name an unknown directory that an unmatched `..` left,
        // or climb past a Windows prefix or root to reach an unanchored target.
        if !matches!(part, Component::Normal(_)) {
            return None;
        }
        result.push("..");
    }
    for &part in target {
        #[cfg(windows)]
        if let Component::Normal(name) = part {
            if !Path::new(name).components().eq(Some(part)) {
                // A normal name like "x:stream" must not become a drive prefix.
                let mut escaped = std::ffi::OsString::from(r".\");
                escaped.push(name);
                if !Path::new(&escaped).components().skip(1).eq(Some(part)) {
                    // A literal slash in a verbatim name cannot be expressed in
                    // an ordinary relative path. Keep the original prefix.
                    return Some(path.to_path_buf());
                }
                result.push(escaped);
                continue;
            }
        }
        result.push(part.as_os_str());
    }
    Some(result)
}

fn normalized_components(path: &Path) -> Vec<Component<'_>> {
    let mut parts = path.components().peekable();
    let mut normalized = Vec::new();
    if let Some(Component::Prefix(_)) = parts.peek() {
        normalized.extend(parts.next());
    }
    // Include implicit roots (such as a Windows share without a trailing slash).
    if path.has_root() {
        normalized.push(Component::RootDir);
    }
    for part in parts {
        match part {
            Component::CurDir | Component::RootDir => {}
            Component::ParentDir if matches!(normalized.last(), Some(Component::Normal(_))) => {
                normalized.pop();
            }
            Component::ParentDir if normalized.last() == Some(&Component::RootDir) => {}
            part => normalized.push(part),
        }
    }
    normalized
}

#[cfg(feature = "camino")]
mod utf8_paths {
    use camino::{Utf8Path, Utf8PathBuf};

    /// Construct a relative UTF-8 path from a provided base directory path to the provided path.
    ///
    /// The paths are compared lexically: `.` and `..` are resolved without consulting
    /// the filesystem, so the result does not account for symbolic links.
    ///
    /// Requires the `camino` feature.
    ///
    /// ```rust
    /// # extern crate camino;
    /// use camino::*;
    /// use pathdiff::diff_utf8_paths;
    ///
    /// assert_eq!(diff_utf8_paths("/foo/bar",      "/foo/bar/baz"),  Some("../".into()));
    /// assert_eq!(diff_utf8_paths("/foo/bar/baz",  "/foo/bar"),      Some("baz".into()));
    /// assert_eq!(diff_utf8_paths("/foo/bar/quux", "/foo/bar/baz"),  Some("../quux".into()));
    /// assert_eq!(diff_utf8_paths("/foo/bar/baz",  "/foo/bar/quux"), Some("../baz".into()));
    /// assert_eq!(diff_utf8_paths("/foo/bar",      "/foo/bar/quux"), Some("../".into()));
    ///
    /// assert_eq!(diff_utf8_paths("/foo/bar",      "baz"),           Some("/foo/bar".into()));
    /// assert_eq!(diff_utf8_paths("/foo/bar",      "/baz"),          Some("../foo/bar".into()));
    /// assert_eq!(diff_utf8_paths("foo",           "bar"),           Some("../foo".into()));
    ///
    /// assert_eq!(
    ///     diff_utf8_paths(&"/foo/bar/baz", "/foo/bar".to_string()),
    ///     Some("baz".into())
    /// );
    /// assert_eq!(
    ///     diff_utf8_paths(Utf8Path::new("/foo/bar/baz"), Utf8Path::new("/foo/bar").to_path_buf()),
    ///     Some("baz".into())
    /// );
    /// ```
    #[cfg_attr(docsrs, doc(cfg(feature = "camino")))]
    pub fn diff_utf8_paths<P, B>(path: P, base: B) -> Option<Utf8PathBuf>
    where
        P: AsRef<Utf8Path>,
        B: AsRef<Utf8Path>,
    {
        let diff = super::diff_paths(path.as_ref().as_std_path(), base.as_ref().as_std_path())?;
        // All components come from UTF-8 paths or the literal "..".
        Utf8PathBuf::from_path_buf(diff).ok()
    }
}

#[cfg(feature = "camino")]
pub use crate::utf8_paths::*;

#[cfg(test)]
mod tests {
    use super::*;
    use cfg_if::cfg_if;

    #[test]
    fn test_absolute() {
        fn abs(path: &str) -> String {
            // Absolute paths look different on Windows vs Unix.
            cfg_if! {
                if #[cfg(windows)] {
                    format!("C:\\{}", path)
                } else {
                    format!("/{}", path)
                }
            }
        }

        assert_diff_paths(&abs("foo"), &abs("bar"), Some("../foo"));
        assert_diff_paths(&abs("foo"), "bar", Some(&abs("foo")));
        assert_diff_paths("foo", &abs("bar"), None);
        assert_diff_paths("foo", "bar", Some("../foo"));
    }

    #[test]
    fn test_identity() {
        assert_diff_paths(".", ".", Some(""));
        assert_diff_paths("../foo", "../foo", Some(""));
        assert_diff_paths("./foo", "./foo", Some(""));
        assert_diff_paths("/foo", "/foo", Some(""));
        assert_diff_paths("foo", "foo", Some(""));
        assert_diff_paths("./foo", "foo", Some(""));
        assert_diff_paths("foo", "./foo", Some(""));
        assert_diff_paths("foo/foo", "./foo/foo", Some(""));

        assert_diff_paths("../foo/bar/baz", "../foo/bar/baz", Some("".into()));
        assert_diff_paths("foo/bar/baz", "foo/bar/baz", Some(""));
    }

    #[test]
    fn test_subset() {
        assert_diff_paths("foo", "fo", Some("../foo"));
        assert_diff_paths("fo", "foo", Some("../fo"));
    }

    #[test]
    fn test_empty() {
        assert_diff_paths("", "", Some(""));
        assert_diff_paths("foo", "", Some("foo"));
        assert_diff_paths("", "foo", Some(".."));
    }

    #[test]
    fn test_relative() {
        assert_diff_paths("../foo", "../bar", Some("../foo"));
        assert_diff_paths("../foo", "../foo/bar/baz", Some("../.."));
        assert_diff_paths("../foo/bar/baz", "../foo", Some("bar/baz"));
        assert_diff_paths("../foo", "bar", Some("../../foo"));
        assert_diff_paths("foo", "../bar", None);

        assert_diff_paths("foo/bar/baz", "foo", Some("bar/baz"));
        assert_diff_paths("foo/bar/baz", "foo/bar", Some("baz"));
        assert_diff_paths("foo/bar/baz", "foo/bar/baz", Some(""));
        assert_diff_paths("foo/bar/baz", "foo/bar/baz/", Some(""));

        assert_diff_paths("foo/bar/baz/", "foo", Some("bar/baz"));
        assert_diff_paths("foo/bar/baz/", "foo/bar", Some("baz"));
        assert_diff_paths("foo/bar/baz/", "foo/bar/baz", Some(""));
        assert_diff_paths("foo/bar/baz/", "foo/bar/baz/", Some(""));

        assert_diff_paths("foo/bar/baz", "foo/", Some("bar/baz"));
        assert_diff_paths("foo/bar/baz", "foo/bar/", Some("baz"));
        assert_diff_paths("foo/bar/baz", "foo/bar/baz", Some(""));
    }

    #[test]
    fn test_base_with_parent_directory() {
        assert_diff_paths(
            "some/path",
            "some/foo/bar/../baz/path",
            Some("../../../path"),
        );
        assert_diff_paths("some/path", "some/path/sub/..", Some(""));
        assert_diff_paths("some/path", "some/sub/../../other", Some("../some/path"));
        assert_diff_paths("some/path", "sub/../../other", None);
        assert_diff_paths("../a", "../b/c/..", Some("../a"));
        assert_diff_paths("a/x/../target", "a/b/../c", Some("../target"));
        assert_diff_paths("a/b/../x", "a/b/../../y", Some("../a/x"));
        assert_diff_paths("", "../base", None);
    }

    #[test]
    fn test_normalize_before_finding_common_prefix() {
        assert_diff_paths("../a", "b/../..", Some("a"));
        assert_diff_paths("../a", "b/../../a", Some(""));
        assert_diff_paths("../../a", "../b/../..", Some("a"));
        assert_diff_paths("some/path", "some/foo/../path", Some(""));
        assert_diff_paths("a/b/c/d", "a/x/../b/c/e", Some("../d"));
        assert_diff_paths("a/b/..", "a/b/..", Some(""));
        assert_diff_paths("../x", "a/../../..", None);
        assert_diff_paths("/a", "/../a", Some(""));
    }

    #[cfg(unix)]
    #[test]
    fn test_parents_at_root() {
        assert_diff_paths("/a/x", "/a/../../../b", Some("../a/x"));
        assert_diff_paths("/x", "/../b", Some("../x"));
    }

    #[cfg(windows)]
    #[test]
    fn test_windows_anchors() {
        assert_diff_paths(r"C:\a", r"C:\..\..\a", Some(""));
        assert_diff_paths(r"C:\foo", r"D:\..\..\..\bar", Some(r"C:\foo"));
        assert_diff_paths("a", r"\..", None);
        assert_diff_paths(r"C:..\a", r"C:b\..\..", Some("a"));
        assert_diff_paths(r"C:a", r"C:..", None);
        assert_diff_paths(r"C:a", r"C:\dir", None);
        assert_diff_paths(r"C:a", r"D:b", Some(r"C:a"));
        assert_diff_paths(r"dir\x:stream", r"dir", Some(r".\x:stream"));
        assert_diff_paths(r"dir\x:stream", r"dir\child", Some(r"..\x:stream"));
        assert_diff_paths(r"\\?\C:\a\x/y", r"\\?\C:\a\b", Some(r"\\?\C:\a\x/y"));
        assert_diff_paths(r"\\?\C:\a\target", r"\\?\C:\a\.\b", Some(r"..\target"));
        assert_diff_paths(r"\\server\share\a", r"\\server\share\..", Some("a"));
    }

    #[test]
    fn test_current_directory() {
        assert_diff_paths(".", "foo", Some("../."));
        assert_diff_paths("foo", ".", Some("foo"));
        assert_diff_paths("/foo", "/.", Some("foo"));

        assert_diff_paths("./foo/bar/baz", "foo", Some("bar/baz"));
        assert_diff_paths("foo/bar/baz", "./foo", Some("bar/baz"));
        assert_diff_paths("./foo/bar/baz", "./foo", Some("bar/baz"));
    }

    fn assert_diff_paths(path: &str, base: &str, expected: Option<&str>) {
        assert_eq!(diff_paths(path, base), expected.map(|s| s.into()));
        #[cfg(feature = "camino")]
        assert_eq!(diff_utf8_paths(path, base), expected.map(|s| s.into()));
    }
}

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
/// Parent components in the base are interpreted lexically. This function does not
/// consult the filesystem, so it cannot account for symbolic links.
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
        if path.is_absolute() {
            Some(PathBuf::from(path))
        } else {
            None
        }
    } else {
        let mut target = path.components().peekable();
        let mut source = base.components().peekable();
        let mut shared = 0;

        if target.peek() == Some(&Component::CurDir) {
            target.next();
        }
        if source.peek() == Some(&Component::CurDir) {
            source.next();
            shared += 1;
        }
        while target.peek().is_some() && target.peek() == source.peek() {
            target.next();
            source.next();
            shared += 1;
        }

        // In the unshared base, a parent cancels a preceding directory instead
        // of adding another level to climb. Surplus parents cross the fork.
        let (mut up, mut crossed) = (0usize, 0usize);
        for part in source {
            match part {
                Component::ParentDir if up > 0 => up -= 1,
                Component::ParentDir => crossed += 1,
                _ => up += 1,
            }
        }

        let mut result = PathBuf::new();
        for _ in 0..up {
            result.push("..");
        }
        if crossed != 0 {
            // Re-enter the part of the shared prefix that the base climbed out
            // of. Keep target components after the fork exactly as supplied.
            let mut prefix = Vec::new();
            for part in base.components().take(shared) {
                match part {
                    Component::CurDir => {}
                    Component::ParentDir if matches!(prefix.last(), Some(Component::Normal(_))) => {
                        prefix.pop();
                    }
                    Component::ParentDir if prefix.last() == Some(&Component::RootDir) => {}
                    part => prefix.push(part),
                }
            }
            let mut tail = prefix.len();
            for _ in 0..crossed {
                match prefix[..tail].last() {
                    Some(Component::Normal(_)) => tail -= 1,
                    Some(Component::RootDir) => break,
                    _ => return None,
                }
            }
            result.extend(prefix[tail..].iter().map(|part| part.as_os_str()));
        }
        result.extend(target.map(|part| part.as_os_str()));
        Some(result)
    }
}

#[cfg(feature = "camino")]
mod utf8_paths {
    use camino::{Utf8Path, Utf8PathBuf};

    /// Construct a relative UTF-8 path from a provided base directory path to the provided path.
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
        assert_diff_paths("a/x/../target", "a/b/../c", Some("../x/../target"));
        assert_diff_paths("a/b/../x", "a/b/../../y", Some("../a/x"));
        assert_diff_paths("", "../base", None);
    }

    #[cfg(unix)]
    #[test]
    fn test_parents_at_root() {
        assert_diff_paths("/a/x", "/a/../../../b", Some("../a/x"));
        assert_diff_paths("/x", "/../b", Some("../x"));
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

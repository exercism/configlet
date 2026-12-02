//! Reading and writing files.

use crate::error::{Error, Result};
use std::path::{Component, Path, PathBuf};

/// Returns `path` without `.` components, repeated separators or a trailing
/// separator, and with each `dir/..` pair removed. configlet prints many
/// paths, and this keeps them short: `-t ./python/` gives
/// `python/config.json`.
pub fn normalize(path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref();
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => (),
            Component::ParentDir
                if matches!(result.components().next_back(), Some(Component::Normal(_))) =>
            {
                result.pop();
            }
            c => result.push(c),
        }
    }
    if result.as_os_str().is_empty() && !path.as_os_str().is_empty() {
        result.push(".");
    }
    result
}

/// Returns the contents of the file at `path`.
pub fn read(path: &Path) -> Result<String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())),
        Err(_) => Err(Error::Usage(format!("cannot open: {}", path.display()))),
    }
}

/// Writes `contents` to the file at `path`, creating its directory if needed.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result {
    if let Some(dir) = path.parent() {
        create_dir(dir)?;
    }
    std::fs::write(path, contents)
        .map_err(|_| Error::Usage(format!("cannot open: {}", path.display())))
}

/// Creates the directory `dir`, and any missing parent directories.
pub fn create_dir(dir: &Path) -> Result {
    std::fs::create_dir_all(dir).map_err(|e| Error::Usage(format!("{e}: {}", dir.display())))
}

/// Returns true if the file at `path` has exactly the given contents.
pub fn has_contents(path: &Path, contents: impl AsRef<[u8]>) -> bool {
    std::fs::read(path).is_ok_and(|c| c == contents.as_ref())
}

/// Returns the names of the subdirectories of `dir`, in alphabetical order.
/// A symlink is never included.
pub fn sorted_subdirs(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_examples() {
        for (path, expected) in [
            ("usr/lib", "usr/lib"),
            ("usr/lib/", "usr/lib"),
            ("", ""),
            (".", "."),
            ("./", "."),
            ("usr/lib/../bin", "usr/bin"),
            ("./cfgt/../cfgt//", "cfgt"),
            ("./nonexist", "nonexist"),
            ("../cfgt", "../cfgt"),
            ("a/../../b", "../b"),
            ("/a/b", "/a/b"),
        ] {
            assert_eq!(normalize(path), Path::new(expected), "{path:?}");
        }
        assert_eq!(
            normalize(".").join("config.json"),
            Path::new("./config.json")
        );
    }
}

//! File system helpers that exit with an error message on failure.

use crate::cli::show_error;

/// Returns the contents of the file at `path`.
pub fn read(path: &str) -> String {
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()),
        Err(_) => show_error(&format!("cannot open: {path}")),
    }
}

/// Writes `contents` to the file at `path`, creating its directory if needed.
pub fn write(path: &str, contents: impl AsRef<[u8]>) {
    create_dir(&crate::path::parent(path));
    if std::fs::write(path, contents).is_err() {
        show_error(&format!("cannot open: {path}"));
    }
}

/// Creates the directory `dir`, and any missing parent directories.
pub fn create_dir(dir: &str) {
    if !dir.is_empty()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        show_error(&format!("{e}: {dir}"));
    }
}

/// Returns the names of the subdirectories of `dir`, in alphabetical order.
/// A symlink is never included.
pub fn sorted_subdirs(dir: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

//! Writers for offline HTML reports and their companion files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

/// Fill the single `placeholder` in `template` with `data` as JSON and write
/// the page to `output`.
///
/// Less-than signs are escaped, so a serialized string cannot end the script
/// element that holds the data. The escaped text remains valid JSON.
pub fn write_html<T: Serialize>(
    output: &Path,
    template: &str,
    placeholder: &str,
    data: &T,
) -> Result<()> {
    ensure!(
        template.matches(placeholder).count() == 1,
        "report template must contain exactly one {placeholder} placeholder"
    );
    let embedded = serde_json::to_string(data)?.replace('<', "\\u003c");
    write_file(output, template.replace(placeholder, &embedded))
}

/// Write `data` to `path` as pretty-printed JSON.
pub fn write_json<T: Serialize>(path: &Path, data: &T) -> Result<()> {
    write_file(path, serde_json::to_vec_pretty(data)?)
}

/// Write `contents` to `path`, creating its parent directory. Errors name the
/// path.
pub fn write_file(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    fs::write(path, contents).with_context(|| format!("write {}", path.display()))
}

/// Companion of a report: `output` with `extension` in place of its own.
pub fn companion(output: &Path, extension: &str) -> PathBuf {
    output.with_extension(extension)
}

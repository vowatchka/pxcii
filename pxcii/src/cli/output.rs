//! Output targets of the render command: the terminal or a text file.

use std::io::Write;
use std::path::{Path, PathBuf};

use pxcii_core::Format;

use crate::cli::{report, Failure};

/// Where the rendered picture goes.
#[derive(Debug)]
pub(crate) enum Target {
    /// The terminal, with colour escape sequences.
    Stdout,
    /// A plain-text file without colour.
    Text(PathBuf),
}

/// Resolves the target from `-o` and `--format`.
///
/// `-` and a missing `-o` both mean stdout. A path with an image extension, or an explicit
/// `--format`, asks for an image file, which this stage does not write yet.
pub(crate) fn resolve(output: Option<&Path>, format: Option<Format>) -> Result<Target, Failure> {
    let path = output.filter(|path| *path != Path::new("-"));
    let format = format.or_else(|| path.and_then(image_format));
    if let Some(format) = format {
        report::image_format_hints(format);
        let destination =
            path.map_or_else(|| "stdout".to_owned(), |path| path.display().to_string());
        return Err(Failure::unsupported(format!(
            "image output to {destination} arrives in stage 5; write the text to a .txt file"
        )));
    }
    match path {
        Some(path) => Ok(Target::Text(path.to_owned())),
        None => Ok(Target::Stdout),
    }
}

/// Format named by the extension of `path`, if any.
fn image_format(path: &Path) -> Option<Format> {
    path.extension()
        .and_then(|extension| Format::from_ext(&extension.to_string_lossy()))
}

/// Writes `text` to stdout, flushing the buffer.
pub(crate) fn write_stdout(text: &str) -> Result<(), Failure> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|error| Failure::input(format!("cannot write to stdout: {error}")))
}

/// Writes `text` to `path`, refusing to replace an existing file unless `force` is set.
pub(crate) fn write_text(path: &Path, text: &str, force: bool) -> Result<(), Failure> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).truncate(true);
    if force {
        open.create(true);
    } else {
        open.create_new(true);
    }
    let written = open
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()));
    written.map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            Failure::input(format!(
                "{} already exists; pass --force to overwrite",
                path.display()
            ))
        } else {
            Failure::input(format!("cannot write {}: {error}", path.display()))
        }
    })
}

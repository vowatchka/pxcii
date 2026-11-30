//! Output targets of the render command: the terminal, a text file or an image file.

use std::io::Write;
use std::path::{Path, PathBuf};

use pxcii_core::Format;

use crate::cli::Failure;

/// Where the rendered picture goes.
#[derive(Debug)]
pub(crate) enum Target {
    /// The terminal, with colour escape sequences.
    Stdout,
    /// A plain-text file without colour.
    Text(PathBuf),
    /// An image file; a missing path means stdout.
    Image {
        /// Destination file, or `None` for stdout.
        path: Option<PathBuf>,
        /// Format the picture is encoded in.
        format: Format,
    },
}

/// Resolves the target from `-o` and `--format`.
///
/// `-` and a missing `-o` both mean stdout. A path with an image extension, or an explicit
/// `--format`, asks for an image; anything else is written as plain text.
pub(crate) fn resolve(output: Option<&Path>, format: Option<Format>) -> Target {
    let path = output.filter(|path| *path != Path::new("-"));
    let format = format.or_else(|| path.and_then(image_format));
    match format {
        Some(format) => Target::Image {
            path: path.map(Path::to_path_buf),
            format,
        },
        None => path.map_or(Target::Stdout, |path| Target::Text(path.to_owned())),
    }
}

/// Format named by the extension of `path`, if any.
fn image_format(path: &Path) -> Option<Format> {
    path.extension()
        .and_then(|extension| Format::from_ext(&extension.to_string_lossy()))
}

/// Writes `bytes` to stdout, flushing the buffer.
pub(crate) fn write_stdout(bytes: &[u8]) -> Result<(), Failure> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(|error| Failure::input(format!("cannot write to stdout: {error}")))
}

/// Writes `text` to `path`, refusing to replace an existing file unless `force` is set.
pub(crate) fn write_text(path: &Path, text: &str, force: bool) -> Result<(), Failure> {
    write_file(path, text.as_bytes(), force)
}

/// Writes `bytes` to `path`, refusing to replace an existing file unless `force` is set.
pub(crate) fn write_file(path: &Path, bytes: &[u8], force: bool) -> Result<(), Failure> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).truncate(true);
    if force {
        open.create(true);
    } else {
        open.create_new(true);
    }
    let written = open.open(path).and_then(|mut file| file.write_all(bytes));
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

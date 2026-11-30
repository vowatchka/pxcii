//! Hints about the target format, printed to stderr with the `hint:` prefix.

use pxcii_core::Format;

/// Prints the limitations of the requested image format.
pub(crate) fn image_format_hints(format: Format) {
    if format == Format::Jpeg {
        eprintln!("hint: JPEG output is lossy and blurs glyphs; use PNG to keep them sharp");
    }
}

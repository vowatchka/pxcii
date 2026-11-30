//! Hints about the picture and the chosen format, printed to stderr with the `hint:` prefix.

use pxcii_core::Warning;

/// Prints the limitations the pipeline reported, one `hint:` line each.
pub(crate) fn hints(warnings: &[Warning]) {
    for warning in warnings {
        eprintln!("hint: {warning}");
    }
}

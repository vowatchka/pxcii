//! Command line front end: the render command, its output targets and error reporting.

pub(crate) mod render_cmd;

mod console;
mod output;
mod report;

/// A command failure: the message goes to stderr and the code to the process exit status.
#[derive(Debug)]
pub(crate) struct Failure {
    /// Text printed as `pxcii: <message>`.
    pub(crate) message: String,
    /// Process exit code.
    pub(crate) code: u8,
}

impl Failure {
    /// Failure to read an input or write an output file.
    pub(crate) fn input(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 1,
        }
    }

    /// The input format is not supported.
    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 3,
        }
    }
}

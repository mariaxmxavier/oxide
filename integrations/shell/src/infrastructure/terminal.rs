//! ANSI styling for the terminal output of `oxide-shell`.
//!
//! Color is used only when the target stream is a terminal and `NO_COLOR` is unset.
//! Otherwise text is returned unchanged, so piped output and JSON stay plain.
//! Palette matches `cli/src/infrastructure/reporter.rs`.

use std::io::{self, IsTerminal};

/// Semantic text style; each maps to one ANSI sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Successful result (green).
    Ok,
    /// Non-fatal warning (yellow).
    Warn,
    /// Failure message (bold red).
    Failure,
    /// Section header (bold).
    Header,
}

impl Style {
    /// ANSI SGR parameters for this style.
    const fn code(self) -> &'static str {
        match self {
            Self::Ok => "32",
            Self::Warn => "33",
            Self::Failure => "1;31",
            Self::Header => "1",
        }
    }
}

/// Decides whether one output stream receives ANSI color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminal {
    color: bool,
}

impl Terminal {
    /// Creates a styler for stdout.
    #[must_use]
    pub fn stdout() -> Self {
        Self::new(io::stdout().is_terminal())
    }

    /// Creates a styler for stderr.
    #[must_use]
    pub fn stderr() -> Self {
        Self::new(io::stderr().is_terminal())
    }

    /// Creates a styler for a stream; `is_terminal` says whether that stream is a terminal.
    #[must_use]
    pub fn new(is_terminal: bool) -> Self {
        Self {
            color: is_terminal && std::env::var_os("NO_COLOR").is_none(),
        }
    }

    /// Returns `text` wrapped in the ANSI sequence for `style`, or unchanged without color.
    #[must_use]
    pub fn paint(self, style: Style, text: &str) -> String {
        if self.color {
            format!("\x1b[{}m{text}\x1b[0m", style.code())
        } else {
            text.to_owned()
        }
    }
}

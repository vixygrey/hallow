//! `--vigil` and `--divine`, text and JSON printing, and label colors (#122, #123).

use std::io::IsTerminal;

/// ANSI colors for status labels in text output, keyed by the exact uppercase
/// label each line prints (`_LABEL_COLORS` in `safe_files.py`). Labels not listed
/// print uncolored.
const LABEL_COLORS: &[(&str, &str)] = &[
    ("CREATE", "32"), // green: will be written
    ("INSTALL", "32"),
    ("CONFIRMED", "32"),
    ("READY", "32"),
    ("PLANNED", "36"), // cyan: informational, already accounted for
    ("BACKUP", "36"),
    ("FONT", "36"),
    ("PRESERVE", "33"), // yellow: an acknowledged, ongoing conflict
    ("PROTECTED", "33"),
    ("MISSING", "33"),
    ("INSTALLED", "90"), // gray: steady state, nothing to do
    ("UNCHANGED", "90"),
    ("RETAINED FONT", "90"),
    ("BLOCKED", "31"), // red
    ("CONFLICT", "31"),
    ("COMMAND-CONFLICT", "31"),
];

/// A status label, wrapped in its ANSI color when stdout is a terminal.
pub fn paint(label: &str) -> String {
    paint_for(label, std::io::stdout().is_terminal())
}

/// A status label, wrapped in its ANSI color when `terminal` is true.
pub fn paint_for(label: &str, terminal: bool) -> String {
    match LABEL_COLORS.iter().find(|(name, _)| *name == label) {
        Some((_, code)) if terminal => format!("\x1b[{code}m{label}\x1b[0m"),
        _ => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_labels_are_colored_only_on_a_terminal() {
        assert_eq!(paint_for("BACKUP", true), "\x1b[36mBACKUP\x1b[0m");
        assert_eq!(paint_for("BLOCKED", true), "\x1b[31mBLOCKED\x1b[0m");
        assert_eq!(paint_for("BACKUP", false), "BACKUP");
    }

    #[test]
    fn unknown_labels_are_never_colored() {
        assert_eq!(paint_for("APP", true), "APP");
        assert_eq!(paint_for("backup", true), "backup");
    }
}

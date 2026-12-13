//! Terminal input and output (#117): where reports go, whether a terminal is
//! attached, and the guided rite's answers (#135), so output, colors, and
//! prompts can be checked in tests.

use std::collections::VecDeque;
use std::io::{self, BufRead, IsTerminal, Write};

/// Where a rite writes, and whether it is talking to a terminal.
pub trait Console {
    fn out(&mut self) -> &mut dyn Write;
    fn err(&mut self) -> &mut dyn Write;
    fn stdin_is_terminal(&self) -> bool;
    fn stdout_is_terminal(&self) -> bool;

    /// stdout and stderr together, for work that writes to both.
    fn streams(&mut self) -> (&mut dyn Write, &mut dyn Write);

    /// One line typed on stdin, without its line ending; `None` at the end
    /// of input.
    fn read_line(&mut self) -> io::Result<Option<String>>;

    /// Both stdin and stdout are terminals: the guided rite is possible.
    fn is_terminal(&self) -> bool {
        self.stdin_is_terminal() && self.stdout_is_terminal()
    }
}

/// The process's own stdout and stderr, with terminals detected once.
pub struct ProcessConsole {
    out: io::Stdout,
    err: io::Stderr,
    stdin_terminal: bool,
    stdout_terminal: bool,
}

impl ProcessConsole {
    pub fn new() -> Self {
        ProcessConsole {
            out: io::stdout(),
            err: io::stderr(),
            stdin_terminal: io::stdin().is_terminal(),
            stdout_terminal: io::stdout().is_terminal(),
        }
    }
}

impl Default for ProcessConsole {
    fn default() -> Self {
        Self::new()
    }
}

impl Console for ProcessConsole {
    fn out(&mut self) -> &mut dyn Write {
        &mut self.out
    }

    fn err(&mut self) -> &mut dyn Write {
        &mut self.err
    }

    fn streams(&mut self) -> (&mut dyn Write, &mut dyn Write) {
        (&mut self.out, &mut self.err)
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.strip_suffix('\n').unwrap_or(&line);
        Ok(Some(line.strip_suffix('\r').unwrap_or(line).to_string()))
    }

    fn stdin_is_terminal(&self) -> bool {
        self.stdin_terminal
    }

    fn stdout_is_terminal(&self) -> bool {
        self.stdout_terminal
    }
}

/// A console for tests: collects what is written and pretends to be (or not to
/// be) a terminal.
#[derive(Debug, Default)]
pub struct MemoryConsole {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    /// The lines `read_line` answers with, in order; then the end of input.
    pub input: VecDeque<String>,
    pub stdin_terminal: bool,
    pub stdout_terminal: bool,
}

impl MemoryConsole {
    /// A console with no terminal attached.
    pub fn new() -> Self {
        Self::default()
    }

    /// A console attached to a terminal on both stdin and stdout.
    pub fn terminal() -> Self {
        MemoryConsole {
            stdin_terminal: true,
            stdout_terminal: true,
            ..Self::default()
        }
    }

    /// A terminal console that answers prompts with these lines.
    pub fn answering(lines: &[&str]) -> Self {
        MemoryConsole {
            input: lines.iter().map(|line| line.to_string()).collect(),
            ..Self::terminal()
        }
    }

    pub fn out_text(&self) -> String {
        String::from_utf8(self.out.clone()).expect("output is UTF-8")
    }

    pub fn err_text(&self) -> String {
        String::from_utf8(self.err.clone()).expect("errors are UTF-8")
    }
}

impl Console for MemoryConsole {
    fn out(&mut self) -> &mut dyn Write {
        &mut self.out
    }

    fn err(&mut self) -> &mut dyn Write {
        &mut self.err
    }

    fn streams(&mut self) -> (&mut dyn Write, &mut dyn Write) {
        (&mut self.out, &mut self.err)
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        Ok(self.input.pop_front())
    }

    fn stdin_is_terminal(&self) -> bool {
        self.stdin_terminal
    }

    fn stdout_is_terminal(&self) -> bool {
        self.stdout_terminal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_consoles_collect_both_streams() {
        let mut console = MemoryConsole::new();
        writeln!(console.out(), "report").unwrap();
        writeln!(console.err(), "ERROR: refused").unwrap();
        assert_eq!(console.out_text(), "report\n");
        assert_eq!(console.err_text(), "ERROR: refused\n");
        assert!(!console.is_terminal());
    }

    #[test]
    fn a_terminal_needs_both_stdin_and_stdout() {
        assert!(MemoryConsole::terminal().is_terminal());
        let half = MemoryConsole {
            stdin_terminal: true,
            ..MemoryConsole::new()
        };
        assert!(!half.is_terminal());
    }
}

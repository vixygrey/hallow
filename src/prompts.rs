//! The plain line-based guided rite (#135): `ask_profiles`, `ask_yes_no`,
//! and the other prompts in `setup.py`, word for word. Prompts are written to
//! stdout and answered on stdin, and only ever on a terminal. Once the
//! full-screen rite exists (Phase 6), this is the `--plain` fallback.

use crate::catalog::{Circle, Entry};
use crate::console::Console;
use crate::files::{Error, Result};
use crate::pyfmt;

/// Why a guided rite stops when its input ends before it is answered.
pub const UNFINISHED: &str = "The rite was left unfinished; nothing was bound";

/// `_interactive_read`: show `prompt`, then read one answer, stripped.
fn read(console: &mut dyn Console, prompt: &str) -> Result<String> {
    let out = console.out();
    write!(out, "{prompt}")?;
    out.flush()?;
    match console.read_line()? {
        Some(answer) => Ok(pyfmt::strip(&answer).to_string()),
        None => Err(Error::Safety(UNFINISHED.to_string())),
    }
}

/// `ask_yes_no`: `y`, `yes`, `n`, or `no` in any case; nothing takes the
/// default; anything else asks again.
pub fn ask_yes_no(console: &mut dyn Console, question: &str, default: bool) -> Result<bool> {
    let suffix = if default { "[Y/n] " } else { "[y/N] " };
    loop {
        let answer = read(console, &format!("{question} {suffix}"))?.to_lowercase();
        match answer.as_str() {
            "" => return Ok(default),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => writeln!(console.out(), "Answer y or n; the rite waits.")?,
        }
    }
}

/// `ask_profiles`: the circles by number, then a choice of numbers or names
/// (`all` for every circle). Nothing chooses `terminal`, or the first
/// circle if there is no `terminal`. An unknown choice asks again.
pub fn ask_profiles(console: &mut dyn Console, circles: &[Circle]) -> Result<Vec<String>> {
    let names: Vec<&str> = circles.iter().map(|circle| circle.name.as_str()).collect();
    let out = console.out();
    writeln!(out, "\nThe circles of Hallow (available profiles):")?;
    for (position, circle) in circles.iter().enumerate() {
        writeln!(
            out,
            "  {:>2}) {} ({} apps)",
            position + 1,
            circle.name,
            circle.members.len()
        )?;
    }
    let default = if names.contains(&"terminal") {
        "terminal"
    } else {
        names[0]
    };
    let prompt =
        format!("Choose your circles (numbers or names, comma-separated; 'all') [{default}]: ");
    'ask: loop {
        let answer = read(console, &prompt)?;
        if answer.is_empty() {
            return Ok(vec![default.to_string()]);
        }
        if answer.to_lowercase() == "all" {
            return Ok(names.iter().map(|name| name.to_string()).collect());
        }
        let mut chosen: Vec<String> = Vec::new();
        for token in answer
            .split(|c: char| c == ',' || pyfmt::isspace(c))
            .filter(|token| !token.is_empty())
        {
            let number = token
                .bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| token.parse::<usize>().ok())
                .flatten()
                .filter(|number| (1..=names.len()).contains(number));
            let name = match number {
                Some(number) => names[number - 1].to_string(),
                None if names.contains(&token.to_lowercase().as_str()) => token.to_lowercase(),
                None => {
                    writeln!(
                        console.out(),
                        "No circle named {}; choose again.",
                        pyfmt::repr(token)
                    )?;
                    continue 'ask;
                }
            };
            if !chosen.contains(&name) {
                chosen.push(name);
            }
        }
        if !chosen.is_empty() {
            return Ok(chosen);
        }
    }
}

/// `ask_deploy_files`: whether to draw the sigils as well (default yes).
pub fn ask_deploy_files(console: &mut dyn Console) -> Result<bool> {
    ask_yes_no(
        console,
        "Draw the sigils too? Deploy managed configuration files (Zsh, Starship, Fastfetch, Yazi, Kitty)",
        true,
    )
}

/// `ask_trust`: whether to invite one stranger for this rite (default no).
pub fn ask_trust(console: &mut dyn Console, entry: &Entry) -> Result<bool> {
    let out = console.out();
    writeln!(out)?;
    writeln!(
        out,
        "A stranger waits at the threshold: third-party source for {} ({})",
        entry.id(),
        entry.package()
    )?;
    writeln!(out, "  {}", entry.source())?;
    ask_yes_no(console, "Invite it in for this rite?", false)
}

/// `ask_apply`: whether to bind the scried plan now (default no). With
/// nothing to do, there is nothing to ask.
pub fn ask_apply(console: &mut dyn Console, actions: usize) -> Result<bool> {
    if actions == 0 {
        writeln!(
            console.out(),
            "Nothing to bind; the circle is already whole."
        )?;
        return Ok(false);
    }
    ask_yes_no(
        console,
        &format!("Bind the rite now? ({actions} actions)"),
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::MemoryConsole;

    fn circles(names: &[&str]) -> Vec<Circle> {
        names
            .iter()
            .map(|name| Circle {
                name: name.to_string(),
                members: vec!["a".to_string()],
            })
            .collect()
    }

    #[test]
    fn circles_default_to_terminal() {
        let mut console = MemoryConsole::answering(&[""]);
        let chosen = ask_profiles(&mut console, &circles(&["cloud", "terminal"])).unwrap();
        assert_eq!(chosen, ["terminal"]);
        assert_eq!(
            console.out_text(),
            "\nThe circles of Hallow (available profiles):\n   1) cloud (1 apps)\n   2) terminal (1 apps)\n\
             Choose your circles (numbers or names, comma-separated; 'all') [terminal]: "
        );
        let mut console = MemoryConsole::answering(&[""]);
        let chosen = ask_profiles(&mut console, &circles(&["cloud", "ai"])).unwrap();
        assert_eq!(chosen, ["cloud"], "without terminal, the first circle");
    }

    #[test]
    fn circles_are_chosen_by_number_name_or_all() {
        let three = circles(&["base", "terminal", "other"]);
        let mut console = MemoryConsole::answering(&["2, other", "all", " Base  2,2 "]);
        assert_eq!(
            ask_profiles(&mut console, &three).unwrap(),
            ["terminal", "other"]
        );
        assert_eq!(
            ask_profiles(&mut console, &three).unwrap(),
            ["base", "terminal", "other"]
        );
        assert_eq!(
            ask_profiles(&mut console, &three).unwrap(),
            ["base", "terminal"]
        );
    }

    #[test]
    fn an_unknown_circle_asks_again() {
        let mut console = MemoryConsole::answering(&["bogus", "4", ",", "terminal"]);
        let chosen = ask_profiles(&mut console, &circles(&["base", "terminal"])).unwrap();
        assert_eq!(chosen, ["terminal"]);
        let out = console.out_text();
        assert!(
            out.contains("No circle named 'bogus'; choose again.\n"),
            "{out}"
        );
        assert!(
            out.contains("No circle named '4'; choose again.\n"),
            "{out}"
        );
    }

    #[test]
    fn yes_or_no_takes_the_default_and_insists_on_an_answer() {
        let mut console = MemoryConsole::answering(&["", "", "maybe", "Y", "NO"]);
        assert!(ask_yes_no(&mut console, "q?", true).unwrap());
        assert!(!ask_yes_no(&mut console, "q?", false).unwrap());
        assert!(ask_yes_no(&mut console, "q?", false).unwrap());
        assert!(!ask_yes_no(&mut console, "q?", true).unwrap());
        assert_eq!(
            console.out_text(),
            "q? [Y/n] q? [y/N] q? [y/N] Answer y or n; the rite waits.\nq? [y/N] q? [Y/n] "
        );
    }

    #[test]
    fn the_end_of_input_leaves_the_rite_unfinished() {
        let mut console = MemoryConsole::answering(&[]);
        let error = ask_yes_no(&mut console, "q?", true).unwrap_err();
        assert_eq!(error.to_string(), UNFINISHED);
    }

    #[test]
    fn nothing_to_bind_asks_nothing() {
        let mut console = MemoryConsole::answering(&[]);
        assert!(!ask_apply(&mut console, 0).unwrap());
        assert_eq!(
            console.out_text(),
            "Nothing to bind; the circle is already whole.\n"
        );
        let mut console = MemoryConsole::answering(&["y"]);
        assert!(ask_apply(&mut console, 3).unwrap());
        assert_eq!(console.out_text(), "Bind the rite now? (3 actions) [y/N] ");
    }
}

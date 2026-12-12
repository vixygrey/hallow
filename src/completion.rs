//! Hand-written bash and zsh completion scripts (#116), byte for byte with
//! `completion_script()`. Value-taking flags, plain and themed, complete catalog
//! IDs and circle names; every other position completes the flags.

use crate::catalog::Catalog;
use crate::cli::Shell;
use clap::Command;
use std::collections::BTreeSet;

/// Every option string the command accepts, sorted: long flags, their themed
/// aliases, short flags, and help, as argparse's `option_strings` lists them.
pub fn flags(command: &Command) -> BTreeSet<String> {
    let mut command = command.clone();
    command.build();
    let mut flags = BTreeSet::new();
    for argument in command.get_arguments() {
        if let Some(long) = argument.get_long() {
            flags.insert(format!("--{long}"));
        }
        for alias in argument.get_visible_aliases().into_iter().flatten() {
            flags.insert(format!("--{alias}"));
        }
        if let Some(short) = argument.get_short() {
            flags.insert(format!("-{short}"));
        }
    }
    flags
}

/// The completion script for `shell`.
pub fn script(shell: Shell, flags: &BTreeSet<String>, catalog: &Catalog) -> String {
    let join = |values: &BTreeSet<String>| values.iter().cloned().collect::<Vec<_>>().join(" ");
    let ids: BTreeSet<String> = catalog
        .entries()
        .iter()
        .map(|entry| entry.id().to_string())
        .collect();
    let names: BTreeSet<String> = catalog
        .circles()
        .iter()
        .map(|circle| circle.name.clone())
        .collect();
    let (flags, ids, names) = (join(flags), join(&ids), join(&names));
    match shell {
        Shell::Zsh => format!(
            "#compdef setup.sh\n\
             _setup_sh() {{\n\
             \x20 local -a flags ids names\n\
             \x20 flags=({flags})\n\
             \x20 ids=({ids})\n\
             \x20 names=({names})\n\
             \x20 case \"$words[CURRENT-1]\" in\n\
             \x20   --only|--summon|--skip|--banish|--trust|--invite) _values -s , 'catalog id' $ids; return ;;\n\
             \x20   --profile|--circle) _values -s , 'profile' $names; return ;;\n\
             \x20   --format) _values 'format' text json; return ;;\n\
             \x20   --completion) _values 'shell' bash zsh; return ;;\n\
             \x20 esac\n\
             \x20 _describe 'flag' flags\n\
             }}\n\
             compdef _setup_sh setup.sh ./setup.sh\n"
        ),
        Shell::Bash => format!(
            "_setup_sh_complete() {{\n\
             \x20 local cur prev\n\
             \x20 cur=\"${{COMP_WORDS[COMP_CWORD]}}\"\n\
             \x20 prev=\"${{COMP_WORDS[COMP_CWORD-1]}}\"\n\
             \x20 case \"$prev\" in\n\
             \x20   --only|--summon|--skip|--banish|--trust|--invite) COMPREPLY=($(compgen -W \"{ids}\" -- \"$cur\")); return 0 ;;\n\
             \x20   --profile|--circle) COMPREPLY=($(compgen -W \"{names}\" -- \"$cur\")); return 0 ;;\n\
             \x20   --format) COMPREPLY=($(compgen -W \"text json\" -- \"$cur\")); return 0 ;;\n\
             \x20   --completion) COMPREPLY=($(compgen -W \"bash zsh\" -- \"$cur\")); return 0 ;;\n\
             \x20 esac\n\
             \x20 COMPREPLY=($(compgen -W \"{flags}\" -- \"$cur\"))\n\
             }}\n\
             complete -F _setup_sh_complete setup.sh\n\
             complete -F _setup_sh_complete ./setup.sh\n"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli;

    #[test]
    fn flags_include_every_alias_short_flag_and_help() {
        let flags = flags(&cli::command());
        for flag in [
            "--apply",
            "--bind",
            "--bind-plan",
            "--scry",
            "--inscribe",
            "--grimoire",
            "--vigil",
            "--divine",
            "--circle",
            "--summon",
            "--banish",
            "--invite",
            "-i",
            "-h",
            "--help",
        ] {
            assert!(flags.contains(flag), "{flag}");
        }
        assert!(!flags.contains("--version"));
    }

    // Ported from tests/test_interactive.py and tests/test_safety.py.
    #[test]
    fn scripts_offer_themed_flags_and_catalog_ids() {
        let catalog = Catalog::load().unwrap();
        let flags = flags(&cli::command());
        for (shell, marker) in [
            (Shell::Bash, "_setup_sh_complete"),
            (Shell::Zsh, "#compdef setup.sh"),
        ] {
            let text = script(shell, &flags, &catalog);
            for expected in [marker, "--only", "micro", "--trust|--invite"] {
                assert!(text.contains(expected), "{shell:?}: {expected}");
            }
            for flag in [
                "--bind", "--invite", "--scry", "--circle", "--summon", "--banish",
            ] {
                assert!(text.contains(flag), "{shell:?}: {flag}");
            }
        }
    }
}

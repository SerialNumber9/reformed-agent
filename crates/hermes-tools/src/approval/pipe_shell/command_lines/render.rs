// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

use std::ops::Range;

use super::super::lexer::Word;
use crate::approval::token_checks::base_command;

/// Programs whose plain arguments lose their quotes too, as the patterns name
/// their subcommands and targets (`systemctl 'reboot'`).
const PLAIN_ARGS: &[&str] = &[
    "rm",
    "dd",
    "systemctl",
    "init",
    "telinit",
    "shutdown",
    "reboot",
    "halt",
    "poweroff",
    "chmod",
    "docker",
    "apt",
    "apt-get",
    "yum",
    "dnf",
    "pacman",
    "brew",
    "cp",
    "mv",
    "install",
    "sed",
    "tee",
    "kill",
    "killall",
    "crontab",
    "iptables",
    "ifconfig",
    "shred",
    "wipefs",
    "format",
];

/// Where git's subcommand stands in `words`, the first of which is `git`.
pub(in crate::approval) fn git_subcommand_at<'w>(
    words: impl IntoIterator<Item = &'w str>,
) -> Option<usize> {
    let mut skip = true;
    words.into_iter().position(|word| {
        if std::mem::take(&mut skip) {
            return false;
        }
        skip = matches!(
            word,
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env"
        );
        !word.starts_with('-')
    })
}

/// Which `words` lose their quotes when plain, besides commands and options:
/// git's subcommand, or every argument of a program in `PLAIN_ARGS`.
pub(super) fn dequoted(words: &[&Word], start: Option<usize>) -> Range<usize> {
    let Some(at) = start.filter(|&at| !words[at].computed) else {
        return 0..0;
    };
    let program = base_command(&words[at].value);
    if program == "git" {
        let values = words[at..].iter().map(|word| word.value.as_str());
        return git_subcommand_at(values).map_or(0..0, |sub| at + sub..at + sub + 1);
    }
    if PLAIN_ARGS.contains(&program.as_str()) || program.starts_with("mkfs") {
        return at..words.len();
    }
    0..0
}

/// The word as the shell passes it when it is a command, option or `dequoted`
/// word of plain characters, a command without its directory; else as written.
pub(super) fn render<'a>(text: &'a str, word: &'a Word, command: bool, dequoted: bool) -> &'a str {
    let plain = !word.computed
        && !word.value.is_empty()
        && word
            .value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:@%+=,-".contains(c));
    match (plain, command) {
        (true, true) => word
            .value
            .rsplit_once('/')
            .map_or(word.value.as_str(), |(_, name)| name),
        (true, false) if word.value.starts_with('-') || dequoted => &word.value,
        _ => &text[word.start..word.end],
    }
}

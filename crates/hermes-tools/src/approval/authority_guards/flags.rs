// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

/// Whether `arg` is PowerShell's parameter `name` (in lower case) or an abbreviation of it,
/// after `-`, `--` or `/`.
pub(super) fn is_powershell_flag(arg: &str, name: &str) -> bool {
    let arg = arg.to_ascii_lowercase();
    arg.strip_prefix("--")
        .or_else(|| arg.strip_prefix(['-', '/']))
        .is_some_and(|flag| !flag.is_empty() && name.starts_with(flag))
}

/// Whether `arg` is PowerShell's `-Command` in full or as `-c`.
pub(super) fn is_powershell_command(arg: &str) -> bool {
    ["-c", "-command", "/c", "/command"]
        .iter()
        .any(|flag| arg.eq_ignore_ascii_case(flag))
}

/// The subcommand of a package manager, past its options, their values and cargo's
/// `+toolchain`. `lower` holds the command's words in lower case, `exe` first.
pub(super) fn package_publish_subcommand<'a>(exe: &str, lower: &'a [String]) -> Option<&'a str> {
    let valued: &[&str] = match exe {
        "cargo" => &["-c", "--config", "-z", "--color", "--manifest-path"],
        "npm" => &[
            "--prefix",
            "-c",
            "--userconfig",
            "--workspace",
            "-w",
            "--access",
            "--tag",
            "--otp",
            "--registry",
        ],
        "pnpm" => &["-c", "--dir", "--filter", "-f"],
        "yarn" => &["--cwd", "--use-yarnrc"],
        _ => &[],
    };
    let mut skip = true;
    lower.iter().map(String::as_str).find(|word| {
        if std::mem::take(&mut skip) {
            return false;
        }
        skip = valued.contains(word);
        !word.starts_with(['-', '+'])
    })
}

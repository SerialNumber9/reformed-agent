// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

static DENIED_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        Regex::new(r"(?i)\brm\s+--no-preserve-root\s").unwrap(),
        Regex::new(
            r"(?is)\bpython(?:3(?:\.\d+)?)?\s+-c\s+.*(shutil\.rmtree|os\.(remove|unlink))\s*\(",
        )
        .unwrap(),
        Regex::new(r"(?i)\b(shred|wipefs)\b").unwrap(),
        Regex::new(r"(?i)>\s*/dev/sd[a-z]").unwrap(),
    ]
});

/// Patterns that require confirmation.
static CONFIRM_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        // sudo commands
        Regex::new(r"(?i)\bsudo\b").unwrap(),
        // rm -r (but not rm -rf which is denied)
        Regex::new(r"(?i)\brm\s+-(?:[A-Za-z]*r|[A-Za-z]*r[A-Za-z]*f|[A-Za-z]*f[A-Za-z]*r)").unwrap(),
        Regex::new(r"(?i)\brm\s+--recursive\b").unwrap(),
        // System service manipulation
        Regex::new(r"(?i)\bsystemctl\s+(start|stop|restart|enable|disable)\s").unwrap(),
        // Package management
        Regex::new(r"(?i)\b(apt|apt-get|yum|dnf|pacman|brew)\s+(install|remove|purge)\b").unwrap(),
        // Network configuration
        Regex::new(r"(?i)\biptables\b").unwrap(),
        Regex::new(r"(?i)\bifconfig\s").unwrap(),
        // Process killing
        Regex::new(r"(?i)\bkill\s+-9\b").unwrap(),
        Regex::new(r"(?i)\bkillall\s+(?:-[A-Za-z]*9|-[A-Za-z]*KILL|-[A-Za-z]*SIGKILL|-s\s+(?:9|KILL)|-r\b)").unwrap(),
        // Disk operations. The command reader checks format targets before line folding.
        Regex::new(r"(?i)\bformat-volume\b").unwrap(),
        Regex::new(r"(?is)\bdd\s+.*(?:if=/dev/|of=)").unwrap(),
        Regex::new(r"(?i)\bchmod\s+(?:-[A-Za-z]*R[A-Za-z]*\s+|--recursive\s+)?777\s").unwrap(),
        // Cron modifications
        Regex::new(r"(?i)\bcrontab\s+-r\b").unwrap(),
        // SQL destructive operations
        Regex::new(r"(?i)\bdrop\s+table\b").unwrap(),
        // Shell via command string
        Regex::new(r"(?is)\b(?:bash|sh|zsh|ksh)\s+-l?c\b").unwrap(),
        // Shell pipe to sh
        Regex::new(r"\|\s*(ba)?sh\b").unwrap(),
        // Remote script process substitution
        Regex::new(SHELL_REMOTE_PROCESS_SUBSTITUTION).unwrap(),
        // Gateway restarts should go through the service manager so agents do
        // not strand unmanaged background gateway processes.
        Regex::new(r"(?is)\bgateway\s+run\b.*(?:--replace\b|&\s*disown\b|disown\b|&\s*$)")
            .unwrap(),
        // Writing to system directories
        Regex::new(r"(?i)(?:>|>>)\s*/(?:private/)?(?:etc|usr|var|boot|bin)/").unwrap(),
        Regex::new(r"(?i)\|\s*tee\s+/(?:private/)?(?:etc|usr|var|boot|bin)/").unwrap(),
        Regex::new(r"(?i)\b(?:cp|mv|install)\b.*\s/(?:private/)?(?:etc|usr|var|boot|bin)/").unwrap(),
        Regex::new(r"(?i)\bsed\s+(?:-[^\s]*i|--in-place)\b.*\s/(?:private/)?(?:etc|usr|var|boot|bin)/").unwrap(),
        // Project/user managed sensitive files.
        Regex::new(r##"(?i)(?:>|>>)\s*(?:"?\$HERMES_HOME/?|"?\$HOME/?|~/?)(?:\.hermes/)?(?:\.env|\.ssh/authorized_keys)"?"##).unwrap(),
        Regex::new(r#"(?i)(?:>|>>)\s*(?:/?[\w./-]*\.env(?:\.[\w-]+)?|[\w./-]*config\.(?:ya?ml|json|toml))\b"#).unwrap(),
        Regex::new(r#"(?i)\|\s*tee\s+(?:"?\$HERMES_HOME/?|"?\$HOME/?|~/?)?(?:\.hermes/)?(?:\.env(?:\.[\w-]+)?|\.ssh/authorized_keys|[\w./-]*config\.(?:ya?ml|json|toml))"#).unwrap(),
        Regex::new(r#"(?i)\b(?:cp|mv|install)\b.*\s(?:\.env(?:\.[\w-]+)?|/[\w./-]+/\.env(?:\.[\w-]+)?|[\w./-]*config\.(?:ya?ml|json|toml))\s*$"#).unwrap(),
        // Docker operations that affect system
        Regex::new(r"(?i)\bdocker\s+(rm|rmi|system\s+prune)\b").unwrap(),
        // Git force push
        Regex::new(r"(?is)\bgit\s+push\s+.*--force\b").unwrap(),
        Regex::new(r"(?i)\bgit\s+push\s+-f\b").unwrap(),
        // Destructive git tree operations
        Regex::new(r"(?i)\bgit\s+reset\s+--hard\b").unwrap(),
        Regex::new(r"(?i)\bgit\s+clean\s+-[^\n]*f[^\n]*d[^\n]*x").unwrap(),
        // find destructive execution/deletion
        Regex::new(r"(?i)\bfind\b.*-exec(?:dir)?\s+(?:/(?:usr/)?bin/)?rm\b").unwrap(),
        Regex::new(r"(?i)\bfind\b.*\s-delete\b").unwrap(),
    ]
});

/// `format` as a command word, then arguments of the same simple command up
/// to a bare drive letter (`D:`) or a `/dev/` path. The arguments stop at a
/// redirection or the next command, so `ruff format . > /dev/null` and
/// `dotnet format C:\repo\app.sln` do not match.
static FORMAT_DISK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?i)(?:^|[^\w.-])format(?:\.com|\.exe)?["']?\s+"#,
        r#"(?:[^\s;&|<>]+\s+)*?["']?(?:[a-z]:(?:[\s"';&|<>)]|$)|/dev/)"#,
    ))
    .unwrap()
});

static COLON_DEVICE_REDIRECT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i):\s*>\s*(/dev/[^\s;&|<>]*)").unwrap());

static HARDLINE_RM_PROTECTED_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\brm\s+(?:-[A-Za-z]*r[A-Za-z]*f[A-Za-z]*|-[A-Za-z]*f[A-Za-z]*r[A-Za-z]*|--recursive\s+--force|--force\s+--recursive)\s+(?:/|/\*|/(?:home|etc|usr|var|boot|bin)(?:/\*)?|~(?:/|/\*|\*)?|\$HOME)(?:$|[\s)`'"])"#,
    )
    .unwrap()
});

static BLOCK_DEVICE_PATH: &str = concat!(
    r"/dev/(?:(?:sd|hd|vd|xvd)[a-z]+\d*|",
    r"(?:nvme\d+n\d+|mmcblk\d+)(?:p\d+)?)\b",
);

static BLOCK_DEVICE_EXACT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)^{BLOCK_DEVICE_PATH}$")).unwrap());

fn token_base_command(raw: &str) -> String {
    let base = raw.rsplit('/').next().unwrap_or(raw).to_ascii_lowercase();
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".com"))
        .unwrap_or(&base)
        .to_string()
}

fn is_rm_protected_target(raw: &str) -> bool {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    if trimmed.eq_ignore_ascii_case("$HOME")
        || trimmed.eq_ignore_ascii_case("${HOME}")
        || matches!(trimmed, "~" | "~/" | "~/*" | "~*")
    {
        return true;
    }
    let mut collapsed = String::with_capacity(trimmed.len());
    let mut prev_slash = false;
    for ch in trimmed.chars() {
        if ch == '/' {
            if !prev_slash {
                collapsed.push('/');
            }
            prev_slash = true;
        } else {
            collapsed.push(ch);
            prev_slash = false;
        }
    }
    let normalized = if collapsed.len() > 1 {
        collapsed.trim_end_matches('/')
    } else {
        collapsed.as_str()
    };
    matches!(
        normalized,
        "/" | "/*"
            | "/."
            | "/home"
            | "/home/*"
            | "/etc"
            | "/etc/*"
            | "/usr"
            | "/usr/*"
            | "/var"
            | "/var/*"
            | "/boot"
            | "/boot/*"
            | "/bin"
            | "/bin/*"
    )
}

fn parse_rm_tokens(tokens: &[String]) -> (bool, bool, bool, Vec<&str>) {
    let mut has_r = false;
    let mut has_f = false;
    let mut has_no_preserve_root = false;
    let mut after_dd = false;
    let mut targets = Vec::new();
    for tok in tokens.iter().skip(1) {
        if !after_dd && tok == "--" {
            after_dd = true;
            continue;
        }
        if !after_dd && tok.starts_with("--") {
            let opt = tok.to_ascii_lowercase();
            // GNU getopt_long accepts any unambiguous prefix (`--r`..`--recursive`,
            // `--f`..`--force`, `--no-preserve-root`).
            if opt.len() >= 3 && "--recursive".starts_with(&opt) {
                has_r = true;
            } else if opt.len() >= 3 && "--force".starts_with(&opt) {
                has_f = true;
            } else if opt.len() >= 4 && "--no-preserve-root".starts_with(&opt) {
                has_no_preserve_root = true;
            }
            continue;
        }
        if !after_dd
            && tok.starts_with('-')
            && tok.len() > 1
            && tok[1..].bytes().all(|b| b.is_ascii_alphabetic())
        {
            if tok[1..].bytes().any(|b| matches!(b, b'r' | b'R')) {
                has_r = true;
            }
            if tok[1..].bytes().any(|b| matches!(b, b'f' | b'F')) {
                has_f = true;
            }
            continue;
        }
        targets.push(tok.as_str());
    }
    (has_r, has_f, has_no_preserve_root, targets)
}

fn is_kill_force_signal(sig: &str) -> bool {
    sig.eq_ignore_ascii_case("9")
        || sig.eq_ignore_ascii_case("KILL")
        || sig.eq_ignore_ascii_case("SIGKILL")
}

fn parse_kill_tokens(tokens: &[String]) -> (bool, bool) {
    let mut force = false;
    let mut targets_all = false;
    let mut after_dd = false;
    let mut i = 1;
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        if !after_dd && tok == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if !after_dd && (tok == "-s" || tok == "-n" || tok == "--signal") {
            if let Some(sig) = tokens.get(i + 1) {
                if is_kill_force_signal(sig) {
                    force = true;
                }
            }
            i += 2;
            continue;
        }
        if !after_dd {
            if let Some(sig) = tok
                .strip_prefix("--signal=")
                .or_else(|| tok.strip_prefix("-s"))
                .filter(|s| !s.is_empty())
            {
                if is_kill_force_signal(sig) {
                    force = true;
                }
                i += 1;
                continue;
            }
            if let Some(sig) = tok.strip_prefix('-') {
                if is_kill_force_signal(sig) {
                    force = true;
                    i += 1;
                    continue;
                }
            }
        }
        if tok == "-1" {
            targets_all = true;
        }
        i += 1;
    }
    (force, targets_all)
}

pub(super) fn hardline_tokens_reason(tokens: &[String]) -> Option<&'static str> {
    let exe = token_base_command(tokens.first()?);
    if exe == "rm" {
        let (has_r, has_f, _, targets) = parse_rm_tokens(tokens);
        if has_r && has_f && targets.iter().any(|t| is_rm_protected_target(t)) {
            return Some("unrecoverable recursive delete of a protected path");
        }
    } else if exe == "mkfs" || exe.starts_with("mkfs.") {
        if tokens
            .iter()
            .skip(1)
            .any(|tok| BLOCK_DEVICE_EXACT.is_match(tok))
        {
            return Some("filesystem creation on a block device");
        }
    } else if exe == "kill" {
        let (_, targets_all) = parse_kill_tokens(tokens);
        if targets_all {
            return Some("system-wide kill");
        }
    }
    None
}

pub(super) fn denied_tokens_match(tokens: &[String]) -> bool {
    let Some(first) = tokens.first() else {
        return false;
    };
    if token_base_command(first) == "rm" {
        let (_, _, has_no_preserve_root, _) = parse_rm_tokens(tokens);
        if has_no_preserve_root {
            return true;
        }
    }
    false
}

pub(super) fn dangerous_tokens_finding(
    tokens: &[String],
    include_broad_chmod: bool,
) -> Option<(&'static str, &'static str)> {
    let exe = token_base_command(tokens.first()?);
    match exe.as_str() {
        "rm" => {
            let (has_r, _, _, _) = parse_rm_tokens(tokens);
            if has_r {
                return Some(("recursive delete", "recursive delete"));
            }
        }
        "kill" => {
            let (force, _) = parse_kill_tokens(tokens);
            if force {
                return Some(("force kill processes", "force kill processes"));
            }
        }
        "git" => {
            let mut i = 1;
            while i < tokens.len() {
                let tok = tokens[i].as_str();
                if matches!(
                    tok,
                    "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env"
                ) {
                    i += 2;
                    continue;
                }
                if tok.starts_with('-') {
                    i += 1;
                    continue;
                }
                let sub = tok.to_ascii_lowercase();
                let rest = &tokens[i + 1..];
                if sub == "reset" && rest.iter().any(|t| t == "--hard") {
                    return Some((
                        "git reset --hard (destroys uncommitted changes)",
                        "git reset --hard (destroys uncommitted changes)",
                    ));
                }
                if sub == "push" && rest.iter().any(|t| t == "-f" || t == "--force") {
                    return Some((
                        "git force push (rewrites remote history)",
                        "git force push (rewrites remote history)",
                    ));
                }
                if sub == "clean"
                    && rest.iter().any(|t| {
                        t == "--force"
                            || (t.starts_with('-') && !t.starts_with("--") && t.contains('f'))
                    })
                {
                    return Some((
                        "git clean with force (deletes untracked files)",
                        "git clean with force (deletes untracked files)",
                    ));
                }
                break;
            }
        }
        "chmod" => {
            let risky = tokens.iter().skip(1).any(|t| {
                let l = t.to_ascii_lowercase();
                l == "777"
                    || (include_broad_chmod
                        && (l == "666"
                            || ((l.starts_with("o+") || l.starts_with("a+")) && l.contains('w'))))
            });
            if risky {
                return Some((
                    "world/other-writable permissions",
                    "world/other-writable permissions",
                ));
            }
        }
        _ => {}
    }
    None
}

static HARDLINE_MKFS_BLOCK_DEVICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)\bmkfs(?:\.[A-Za-z0-9_+-]+)?\s+{BLOCK_DEVICE_PATH}"
    ))
    .unwrap()
});

static HARDLINE_DD_BLOCK_DEVICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?is)\bdd\b.*\bof={BLOCK_DEVICE_PATH}")).unwrap());

static HARDLINE_REDIRECT_BLOCK_DEVICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?is)(?:>|>>)\s*{BLOCK_DEVICE_PATH}")).unwrap());

static HARDLINE_KILL_ALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bkill\s+(?:-9\s+)?-1\b").unwrap());

/// Host shutdown, reboot or halt, with `verb_end` after the 4 bare verbs.
fn stop_system(verb_end: &str) -> Regex {
    Regex::new(&format!(
        r"(?ix)
        (?:^|;|&&|\|\||`|\$\()\s*
        (?:
            (?:sudo(?:\s+-[A-Za-z0-9_=/-]+)*\s+)?
            (?:env(?:\s+[A-Za-z_][A-Za-z0-9_]*=\S+)*\s+)?
            (?:(?:exec|nohup|setsid|nice|stdbuf|ionice|timeout)(?:\s+(?:-[A-Za-z0-9_=/-]+|\d+[smhd]?))*\s+)*
        )
        (?:
            (?:shutdown|reboot|halt|poweroff){verb_end}|
            (?:init|telinit)\s+(?:0|6)\b|
            systemctl\s+(?:poweroff|reboot|halt|kexec)\b
        )
        "
    ))
    .unwrap()
}

/// `sudo` in list mode (`-l` / `--list`), allowing only unambiguous
/// non-interactive flags ahead of it so `-p -l` or `-ul` still trips.
static SUDO_LIST_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:;|&&|\|\||`|\$\()?\s*sudo[ \t]+(?:(?:-n+|--non-interactive)[ \t]+)*(?:-n*l[ln]*|--list)[ \t]",
    )
    .unwrap()
});

pub(super) fn matches_stop_system(stop_system: &Regex, text: &str) -> bool {
    stop_system
        .find_iter(text)
        .any(|matched| !SUDO_LIST_PREFIX.is_match(matched.as_str()))
}

static HARDLINE_STOP_SYSTEM: LazyLock<Regex> = LazyLock::new(|| stop_system(r"\b"));

/// For a command's own line, whose program has lost its directory, so a
/// script such as `scripts/reboot-vm.sh` must not read as the verb (the
/// raw text keeps `\b`, so nothing it blocked stops being blocked). This is
/// upstream's `\b(?!-|\.(?!exe\b))` without lookahead.
static HARDLINE_STOP_SYSTEM_LINE: LazyLock<Regex> =
    LazyLock::new(|| stop_system(r"(?:\.exe\b|$|[^\w.-])"));

static SUDO_STDIN_GUARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[;&|]\s*)\bsudo\b[^;&|\n]*(?:\s--stdin\b|\s--askpass\b|\s-[A-Za-z]*[SAas][A-Za-z]*\b)")
        .unwrap()
});

static DELETE_FROM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bdelete\s+from\b").unwrap());

static CONTAINER_BACKENDS: &[&str] = &["docker", "singularity", "modal", "daytona"];

enum RuleMatcher {
    Regex(Regex),
    /// A check a regex cannot express, such as a shell lexer. It reads the
    /// raw command: collapsing newlines would change what the shell runs.
    Function(fn(&str) -> bool),
}

struct CommandPatternRule {
    matcher: RuleMatcher,
    key: &'static str,
    description: &'static str,
}

impl CommandPatternRule {
    fn new(pattern: &str, key: &'static str, description: &'static str) -> Self {
        Self {
            matcher: RuleMatcher::Regex(Regex::new(pattern).unwrap()),
            key,
            description,
        }
    }

    /// Regex rules match `collapsed` (newlines as spaces); function rules
    /// read `raw`.
    fn is_match(&self, raw: &str, collapsed: &str) -> bool {
        match &self.matcher {
            RuleMatcher::Regex(regex) => regex.is_match(collapsed),
            RuleMatcher::Function(matches) => matches(raw),
        }
    }
}

/// `bash <(curl ...)` runs a remote script; `a.sh <(curl ...)` names a file.
const SHELL_REMOTE_PROCESS_SUBSTITUTION: &str =
    r"(?is)(?:^|[^\w.-])(?:bash|sh|zsh|ksh|dash)\s+<\s*(?:<\s*)?\(\s*(?:curl|wget)\b";

static DANGEROUS_COMMAND_RULES: LazyLock<Vec<CommandPatternRule>> = LazyLock::new(|| {
    vec![
        CommandPatternRule::new(
            r"(?i)\brm\s+-[A-Za-z]*r",
            "recursive delete",
            "recursive delete",
        ),
        CommandPatternRule::new(
            r"(?i)\brm\s+--recursive\b",
            "recursive delete (long flag)",
            "recursive delete (long flag)",
        ),
        CommandPatternRule::new(
            r"(?i)\bchmod\s+(?:-[A-Za-z]*R[A-Za-z]*\s+|--recursive\s+)?(?:777|666|o\+[rwx]*w|a\+[rwx]*w)\b",
            "world/other-writable permissions",
            "world/other-writable permissions",
        ),
        CommandPatternRule::new(
            r"(?i)\bsystemctl\s+(?:-[^\s]+\s+)*(?:stop|restart|disable|mask)\b",
            "stop/restart system service",
            "stop/restart system service",
        ),
        CommandPatternRule::new(r"(?is)\bdd\s+.*(?:if=|of=)", "disk copy", "disk copy"),
        CommandPatternRule::new(r"(?i)\bdrop\s+(?:table|database)\b", "SQL DROP", "SQL DROP"),
        CommandPatternRule::new(
            r"(?i)\btruncate\s+(?:table\s+)?\w",
            "SQL TRUNCATE",
            "SQL TRUNCATE",
        ),
        CommandPatternRule::new(
            r"(?i)\b(?:bash|sh|zsh|ksh)\s+-[^\s]*c(?:\s+|$)",
            "shell command via -c/-lc flag",
            "shell command via -c/-lc flag",
        ),
        CommandPatternRule {
            matcher: RuleMatcher::Function(pipe_shell::pipes_remote_content_to_shell),
            key: "pipe remote content to shell",
            description: "pipe remote content to shell",
        },
        CommandPatternRule::new(
            SHELL_REMOTE_PROCESS_SUBSTITUTION,
            "execute remote script via process substitution",
            "execute remote script via process substitution",
        ),
        CommandPatternRule {
            matcher: RuleMatcher::Function(pipe_shell::sources_remote_process_substitution),
            key: "execute remote script via process substitution",
            description: "execute remote script via process substitution",
        },
        CommandPatternRule {
            matcher: RuleMatcher::Function(pipe_shell::runs_downloaded_script),
            key: "execute downloaded script",
            description: "run a script the same command downloaded",
        },
        CommandPatternRule::new(
            r"(?is)\bgateway\s+run\b.*(?:--replace\b|&\s*disown\b|disown\b|&\s*$)",
            "unmanaged gateway process start",
            "gateway process should be restarted through systemctl/service management",
        ),
        CommandPatternRule::new(
            r"(?i)(?:>|>>)\s*/(?:private/)?(?:etc|usr|var|boot|bin)/",
            "overwrite system config",
            "overwrite system config",
        ),
        CommandPatternRule::new(
            r"(?i)\|\s*tee\s+/(?:private/)?(?:etc|usr|var|boot|bin)/",
            "overwrite system file via tee",
            "overwrite system file via tee",
        ),
        CommandPatternRule::new(
            r##"(?i)(?:>|>>)\s*(?:"?\$HERMES_HOME/?|"?\$HOME/?|~/?)(?:\.hermes/)?(?:\.env|\.ssh/authorized_keys)"?"##,
            "overwrite project env/config via redirection",
            "overwrite project env/config via redirection",
        ),
        CommandPatternRule::new(
            r#"(?i)\|\s*tee\s+(?:"?\$HERMES_HOME/?|"?\$HOME/?|~/?)?(?:\.hermes/)?(?:\.env(?:\.[\w-]+)?|\.ssh/authorized_keys|[\w./-]*config\.(?:ya?ml|json|toml))"#,
            "overwrite project env/config via tee",
            "overwrite project env/config via tee",
        ),
        CommandPatternRule::new(
            r#"(?i)\b(?:cp|mv|install)\b.*\s(?:\.env(?:\.[\w-]+)?|/[\w./-]+/\.env(?:\.[\w-]+)?|[\w./-]*config\.(?:ya?ml|json|toml))\s*$"#,
            "overwrite project env/config file",
            "overwrite project env/config file",
        ),
        CommandPatternRule::new(
            r"(?i)\bdocker\s+(?:compose\s+)?(?:restart|stop|kill|down)\b",
            "docker restart/stop/kill (container lifecycle)",
            "docker restart/stop/kill (container lifecycle)",
        ),
        CommandPatternRule::new(
            r"(?i)\bdocker\s+(?:rm|rmi|system\s+prune)\b",
            "docker destructive operation",
            "docker destructive operation",
        ),
        CommandPatternRule::new(
            r"(?i)\bgit\s+reset\s+--hard\b",
            "git reset --hard (destroys uncommitted changes)",
            "git reset --hard (destroys uncommitted changes)",
        ),
        CommandPatternRule::new(
            r"(?is)\bgit\s+push\s+.*--force\b",
            "git force push (rewrites remote history)",
            "git force push (rewrites remote history)",
        ),
        CommandPatternRule::new(
            r"(?i)\bgit\s+push\s+-f\b",
            "git force push short flag (rewrites remote history)",
            "git force push short flag (rewrites remote history)",
        ),
        CommandPatternRule::new(
            r"(?i)\bgit\s+clean\s+-[^\n]*f",
            "git clean with force (deletes untracked files)",
            "git clean with force (deletes untracked files)",
        ),
        CommandPatternRule::new(
            r"(?i)\bfind\b.*-exec(?:dir)?\s+(?:/(?:usr/)?bin/)?rm\b",
            "find -exec/-execdir rm",
            "find -exec/-execdir rm",
        ),
        CommandPatternRule::new(r"(?i)\bfind\b.*\s-delete\b", "find -delete", "find -delete"),
        CommandPatternRule::new(
            r"(?i)\bkillall\s+(?:-[A-Za-z]*9|-[A-Za-z]*KILL|-[A-Za-z]*SIGKILL|-s\s+(?:9|KILL)|-r\b)",
            "force kill processes (killall)",
            "force kill processes (killall)",
        ),
        CommandPatternRule::new(
            r"(?i)\bkill\s+-9\b",
            "force kill processes",
            "force kill processes",
        ),
        CommandPatternRule::new(
            r"(?i)\bsudo\b[^;&|\n]*(?:\s--stdin\b|\s--askpass\b|\s-[A-Za-z]*[SAas][A-Za-z]*\b)",
            "sudo with privilege flag (stdin/askpass/shell/list)",
            "sudo with privilege flag (stdin/askpass/shell/list)",
        ),
    ]
});

static SESSION_YOLO: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
static SESSION_APPROVED: LazyLock<Mutex<HashMap<String, HashSet<String>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PERMANENT_APPROVED: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
type GatewayNotifyCallback = Arc<dyn Fn(GatewayApprovalRequest) + Send + Sync + 'static>;
type ApprovalObserverCallback = Arc<dyn Fn(ApprovalHookEvent) + Send + Sync + 'static>;
static GATEWAY_QUEUES: LazyLock<Mutex<HashMap<String, VecDeque<Arc<GatewayApprovalEntry>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static GATEWAY_NOTIFY_CBS: LazyLock<Mutex<HashMap<String, GatewayNotifyCallback>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static APPROVAL_OBSERVERS: LazyLock<Mutex<HashMap<u64, ApprovalObserverCallback>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_APPROVAL_OBSERVER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_GATEWAY_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

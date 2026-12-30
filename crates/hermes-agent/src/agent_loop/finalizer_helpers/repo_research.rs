// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

fn explicit_task_anchors(messages: &[Message]) -> Vec<String> {
    let Some(user) = latest_user_content(messages) else {
        return Vec::new();
    };
    let mut anchors = Vec::new();
    for raw in user.split_whitespace() {
        let token = raw
            .trim()
            .trim_matches(|ch: char| {
                matches!(
                    ch,
                    '`' | '"' | '\'' | ',' | ';' | ':' | '.' | '(' | ')' | '[' | ']' | '{' | '}'
                )
            })
            .trim_start_matches('#');
        if token.len() < 4 {
            continue;
        }
        let token_lc = token.to_ascii_lowercase();
        let explicit = token.contains('@')
            || token.starts_with('/')
            || token.starts_with("http://")
            || token.starts_with("https://")
            || token.contains(".rs")
            || token.contains(".py")
            || token.contains('_')
            || token.contains('-')
            || token.contains('/')
            || token_lc.contains("gmail")
            || token_lc.contains("google")
            || token_lc.contains("solana")
            || token_lc.contains("telegram")
            || token_lc.contains("contextlattice")
            || token_lc.contains("algotrader")
            || token_lc.contains("hermes");
        if explicit {
            anchors.push(token_lc);
        }
    }
    anchors.sort();
    anchors.dedup();
    anchors.truncate(12);
    anchors
}

// For a value-only reply, repeating the tool name or the path would itself be
// an error. Only count a whole field in a successful read. If the user supplied
// a numeric record identifier, it must appear on the same line.
fn read_contains_requested_value(user: &str, answer: &str, result: &str) -> bool {
    let mut ids = user
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| c.is_ascii_punctuation()))
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    let id = ids.next();
    if ids.next().is_some() {
        return false;
    }
    result.lines().any(|line| {
        let mut fields = line.split(|c: char| c.is_whitespace() || matches!(c, ',' | '|'));
        fields.clone().any(|f| f == answer) && id.is_none_or(|key| fields.any(|f| f == key))
    })
}

fn requested_read_path(user: &str, anchors: &[String], path: &str) -> bool {
    let actual = Path::new(path);
    user.split_whitespace()
        .filter_map(normalize_evidence_path_token)
        .any(|token| {
            if !anchors
                .iter()
                .all(|a| a == "read_file" || a.eq_ignore_ascii_case(token.trim_start_matches('.')))
            {
                return false;
            }
            let requested = Path::new(&token);
            requested == actual
                || (requested.is_relative()
                    && actual.is_absolute()
                    && std::env::var_os("TERMINAL_CWD")
                        .map(PathBuf::from)
                        .or_else(|| std::env::current_dir().ok())
                        .is_some_and(|root| root.join(requested) == actual))
        })
}

// Match a read to its result in this turn. A reply can cite the requested
// file by name, or give just the value the user requested from it.
fn answer_matches_requested_read(messages: &[Message], answer: &str, anchors: &[String]) -> bool {
    let user = latest_user_content(messages).unwrap_or_default();
    static CONCISE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)\b(?:answer|reply|return|output|respond)\s+(?:with\s+)?(?:only|just)\b",
        )
        .expect("valid concise reply pattern")
    });
    let cite_file = anchors == ["read_file"];
    let value_only = answer.trim().chars().all(char::is_alphanumeric) && CONCISE.is_match(&user);
    if !cite_file && !value_only {
        return false;
    }
    let names_file = |text: &str, path: &str| {
        text.match_indices(path).any(|(at, _)| {
            // Keep leading dots and internal spaces, even inside quotes or
            // asterisk emphasis. An underscore can begin or end a file name.
            let before = text[..at].trim_end_matches(['`', '\'', '"', '(', '[', '*']);
            let after = text[at + path.len()..]
                .trim_start_matches(['`', '\'', '"', ')', ']', ',', ';', ':', '.', '?', '!', '*']);
            before.chars().next_back().is_none_or(char::is_whitespace)
                && after.chars().next().is_none_or(char::is_whitespace)
        })
    };
    let mut completed = HashMap::new();
    for msg in messages
        .iter()
        .rev()
        .take_while(|m| m.role != MessageRole::User)
    {
        if msg.role == MessageRole::Tool && msg.name.as_deref() == Some("read_file") {
            if let (Some(id), Some(body)) = (&msg.tool_call_id, &msg.content) {
                if let Ok(v) = serde_json::from_str::<Value>(body) {
                    if let Some(text) = v["result"].as_str().filter(|_| v.get("error").is_none()) {
                        completed.insert(
                            id,
                            value_only && read_contains_requested_value(&user, answer.trim(), text),
                        );
                    }
                }
            }
        }
        if msg.role != MessageRole::Assistant {
            continue;
        }
        for call in msg.tool_calls.iter().flatten() {
            let Some(&matches_value) = completed.get(&call.id) else {
                continue;
            };
            if call.function.name != "read_file" {
                continue;
            }
            if let Ok(args) = serde_json::from_str::<Value>(&call.function.arguments) {
                if let Some(path) = args["path"].as_str() {
                    if !path.trim().is_empty()
                        && ((cite_file && names_file(&user, path) && names_file(answer, path))
                            || (matches_value && requested_read_path(&user, anchors, path)))
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn finalizer_task_focus_requires_retry(
    messages: &[Message],
    assistant_text: &str,
    retry_count: u32,
) -> bool {
    if retry_count >= FINALIZER_TASK_FOCUS_MAX_RETRIES {
        return false;
    }
    if assistant_text.trim().is_empty() {
        return false;
    }
    let anchors = explicit_task_anchors(messages);
    if anchors.is_empty() {
        return false;
    }
    let lower = assistant_text.to_ascii_lowercase();
    if answer_matches_requested_read(messages, assistant_text, &anchors)
        || lower.contains("blocked")
        || lower.contains("unproven")
        || lower.contains("cannot verify")
        || lower.contains("not authenticated")
    {
        return false;
    }
    anchors
        .iter()
        .take(8)
        .all(|anchor| !lower.contains(anchor.as_str()))
}

fn repo_research_retry_prompt() -> &'static str {
    "[SYSTEM] Repo research planning contract failed. Before final synthesis, produce a grounded research map.\n\
     Requirements now:\n\
     - include `REPO_RESEARCH_PLAN: complete` when covered, or `REPO_RESEARCH_PLAN: blocked` with exact blockers\n\
     - for complete research, include at least three lines shaped like `workstream=<name> status=<complete|blocked|unproven> file=<existing path> cmd=<probe>`\n\
     - include at least two distinct `file=`/`path=` evidence markers and two distinct `cmd=`/`command=` probes\n\
     - include `confidence=<high|medium|low>`\n\
     - mark uncertain claims as `status=unproven` instead of presenting them as findings."
}

fn repo_research_workstream_evidence_lines(assistant_text: &str) -> usize {
    assistant_text
        .lines()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("workstream=")
                && lower.contains("status=")
                && (lower.contains("file=") || lower.contains("path="))
                && (lower.contains("cmd=") || lower.contains("command="))
        })
        .count()
}

fn repo_research_command_count(assistant_text: &str) -> usize {
    assistant_text
        .lines()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("cmd=") || lower.contains("command=")
        })
        .count()
}

fn finalizer_repo_research_plan_requires_retry(
    messages: &[Message],
    assistant_text: &str,
    retry_count: u32,
) -> bool {
    if retry_count >= FINALIZER_REPO_RESEARCH_PLAN_MAX_RETRIES
        || !detect_exploratory_repo_research_intent(messages)
    {
        return false;
    }
    if assistant_text.trim().is_empty() {
        return false;
    }

    let lower = assistant_text.to_ascii_lowercase();
    let blocked_or_unproven = lower.contains("repo_research_plan: blocked")
        || lower.contains("repo_research_plan=blocked")
        || lower.contains("repo_research_plan: unproven")
        || lower.contains("repo_research_plan=unproven");
    if blocked_or_unproven {
        return !(lower.contains("blocker")
            && (lower.contains("cmd=")
                || lower.contains("command=")
                || lower.contains("file=")
                || lower.contains("path=")));
    }

    let complete = lower.contains("repo_research_plan: complete")
        || lower.contains("repo_research_plan=complete");
    let has_confidence = lower.contains("confidence=high")
        || lower.contains("confidence=medium")
        || lower.contains("confidence=low")
        || lower.contains("confidence:");
    if !complete || !has_confidence {
        return true;
    }

    if repo_research_command_count(assistant_text) < REPO_RESEARCH_MIN_COMMANDS {
        return true;
    }
    if repo_research_workstream_evidence_lines(assistant_text) < REPO_RESEARCH_MIN_WORKSTREAMS {
        return true;
    }
    if extract_explicit_evidence_paths(assistant_text).len() < REPO_RESEARCH_MIN_UNIQUE_FILES {
        return true;
    }
    assistant_references_missing_evidence_paths(assistant_text)
}

/// Maximum command characters on an approval card.
const APPROVAL_COMMAND_MAX_CHARS: usize = 1800;

/// Maximum reason characters on an approval card.
const APPROVAL_DESCRIPTION_MAX_CHARS: usize = 1200;

/// Maximum characters of each preview in a refusal notice, which cannot be approved.
const APPROVAL_REFUSAL_PREVIEW_CHARS: usize = 240;

/// Invisible, line-separator, tag and bidirectional characters, which can hide or reorder what a
/// card shows.
const UNSAFE_APPROVAL_FORMAT_RANGES: &[(char, char)] = &[
    ('\u{061c}', '\u{061c}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{2028}', '\u{202e}'),
    ('\u{2060}', '\u{2069}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{e0000}', '\u{e007f}'),
];

fn is_unsafe_approval_char(ch: char) -> bool {
    if ch.is_control() {
        return !matches!(ch, '\n' | '\t');
    }
    UNSAFE_APPROVAL_FORMAT_RANGES
        .iter()
        .any(|&(lo, hi)| (lo..=hi).contains(&ch))
}

/// The Markdown of an approval card. A code block and an escaped reason show both exactly, over
/// any number of lines.
fn approval_card_text(request: &GatewayApprovalRequest, interactive: bool) -> String {
    let how_to_answer = if interactive {
        ""
    } else {
        "\n\nReply with `/approve` or `/deny`."
    };
    format!(
        "**Command approval required**\n\nCommand:\n```\n{}\n```\n\nReason: {}{how_to_answer}",
        request.command,
        escape_markdown(&request.description)
    )
}

/// Why `card_text` cannot show `request` exactly in one message, if it cannot.
fn approval_refusal_reason(
    request: &GatewayApprovalRequest,
    card_text: &str,
) -> Option<&'static str> {
    let shown = [request.command.as_str(), request.description.as_str()];
    if request.command.chars().count() > APPROVAL_COMMAND_MAX_CHARS {
        Some("command exceeds Telegram's 1800-character approval display limit")
    } else if request.description.chars().count() > APPROVAL_DESCRIPTION_MAX_CHARS {
        Some("approval reason exceeds Telegram's 1200-character display limit")
    } else if shown
        .iter()
        .any(|text| text.contains(is_unsafe_approval_char))
    {
        Some("approval payload contains control or invisible formatting characters")
    } else if shown.iter().any(|text| text.contains(['`', '\\'])) {
        Some("approval payload contains MarkdownV2 code-escape characters")
    } else if sent_len(card_text) > MAX_MESSAGE_LENGTH {
        Some("rendered approval message exceeds Telegram's 4096-character limit")
    } else {
        None
    }
}

fn approval_refusal_notice(request: &GatewayApprovalRequest, reason: &str) -> String {
    let preview = |text: &str| {
        let visible: String = text
            .chars()
            .map(|ch| {
                if is_unsafe_approval_char(ch) {
                    ch.escape_default().to_string()
                } else {
                    ch.to_string()
                }
            })
            .collect();
        truncate_chars(&visible, APPROVAL_REFUSAL_PREVIEW_CHARS)
    };
    format!(
        "Command approval blocked on Telegram: {reason}.\n\n\
         Interactive approval buttons were omitted and this request was denied because \
         Telegram cannot display the full command verbatim. Review and run it locally instead.\n\n\
         Command preview:\n{}\n\n\
         Reason preview: {}",
        preview(&request.command),
        preview(&request.description)
    )
}

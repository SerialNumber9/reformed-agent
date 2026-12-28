//! Cutting long Markdown into messages that Telegram accepts.

use super::{to_telegram_markdown_v2, Fence};

/// Where a line that is too long may be cut: after a space or a full-width mark.
const GAPS: [char; 8] = [' ', '。', '，', '、', '；', '：', '！', '？'];

/// Split Markdown so that each part, both as written and as MarkdownV2, has at most `max_utf16`
/// UTF-16 code units. A cut is made at the end of a line where one fits. A code block that is cut
/// goes on as a code block in the next part.
pub(crate) fn split_telegram_markdown_v2(text: &str, max_utf16: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text.to_string();
    while sent_len(&rest) > max_utf16 {
        let (part, next) = first_part(&rest, max_utf16);
        parts.push(part);
        rest = next;
    }
    parts.push(rest);
    if parts.len() > 1 {
        // Telegram refuses a message that shows nothing, which would stop the parts after it.
        parts.retain(|part| !part.trim().is_empty());
    }
    parts
}

/// The UTF-16 length of `text` as written or as MarkdownV2, whichever is longer.
pub(crate) fn sent_len(text: &str) -> usize {
    let rendered = to_telegram_markdown_v2(text);
    text.encode_utf16()
        .count()
        .max(rendered.encode_utf16().count())
}

fn first_part(text: &str, max_utf16: usize) -> (String, String) {
    let mut window = utf16_prefix(text, max_utf16);
    let line_ends = window.rmatch_indices('\n').map(|(at, _)| at + 1);
    let gaps = window
        .rmatch_indices(GAPS)
        .map(|(at, gap)| at + gap.len())
        .filter(|&at| keeps_entities_whole(text, at, max_utf16));
    if let Some(cut) = line_ends
        .chain(gaps)
        .find_map(|at| cut_at(text, at, max_utf16))
    {
        return cut;
    }
    while sent_len(window) > max_utf16 {
        // An escaped character counts twice, so half the surplus is the least that has to go.
        let surplus = sent_len(window).saturating_sub(max_utf16).div_ceil(2);
        let units = window.encode_utf16().count().saturating_sub(surplus);
        window = utf16_prefix(window, units);
    }
    let at = text.ceil_char_boundary(window.len().max(1));
    cut_at(text, at, max_utf16).unwrap_or_else(|| {
        let (part, rest) = text.split_at(at);
        (part.to_string(), rest.to_string())
    })
}

/// `text` up to byte `at`, and what is left for the next part. `None` if the first is too long, or
/// if either would hold a code block without code.
fn cut_at(text: &str, at: usize, max_utf16: usize) -> Option<(String, String)> {
    let (part, rest) = text.split_at(at);
    let part = part.strip_suffix('\n').unwrap_or(part);
    if sent_len(part) > max_utf16 {
        return None;
    }
    let Some((opening, fence)) = open_fence(part) else {
        return Some((part.to_string(), rest.to_string()));
    };
    let has_code = part
        .rsplit_once(opening)
        .is_some_and(|(_, code)| !code.trim().is_empty());
    let has_more_code = rest
        .lines()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| !fence.is_closed_by(line));
    (has_code && has_more_code).then(|| (part.to_string(), format!("{opening}\n{rest}")))
}

/// Whether no link, code span or emphasis lies across byte `at`.
fn keeps_entities_whole(text: &str, at: usize, max_utf16: usize) -> bool {
    let (before, after) = text.split_at(at);
    let after = utf16_prefix(after, max_utf16);
    let apart = to_telegram_markdown_v2(before) + &to_telegram_markdown_v2(after);
    open_fence(before).is_some() || apart == to_telegram_markdown_v2(&format!("{before}{after}"))
}

/// The code block that `text` leaves open, and the line that opens it.
fn open_fence(text: &str) -> Option<(&str, Fence<'_>)> {
    let mut open: Option<(&str, Fence<'_>)> = None;
    for line in text.split('\n') {
        open = match open {
            Some((_, fence)) if fence.is_closed_by(line) => None,
            None => Fence::opened_by(line).map(|fence| (line, fence)),
            still_open => still_open,
        };
    }
    open
}

/// The longest start of `text` with at most `units` UTF-16 code units.
fn utf16_prefix(text: &str, mut units: usize) -> &str {
    let end = text
        .char_indices()
        .find(|(_, c)| match units.checked_sub(c.len_utf16()) {
            Some(left) => {
                units = left;
                false
            }
            None => true,
        });
    &text[..end.map_or(text.len(), |(at, _)| at)]
}

#[cfg(test)]
#[path = "split_tests.rs"]
mod tests;

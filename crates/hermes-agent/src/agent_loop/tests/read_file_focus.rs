// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

use super::{finalizer_task_focus_requires_retry, Message, ToolCall};
use hermes_core::FunctionCall;
use serde_json::json;

const PROMPT: &str = "Use read_file to read sample.txt and return the verification code.";
const ANSWER: &str = "The verification code read from sample.txt is VERIFIED 0123.";

fn turn() -> Vec<Message> {
    vec![
        Message::user(PROMPT),
        Message::assistant_with_tool_calls(
            None,
            vec![ToolCall {
                id: "read1".into(),
                function: FunctionCall {
                    name: "read_file".into(),
                    arguments: json!({"path": "sample.txt"}).to_string(),
                },
                extra_content: None,
            }],
        ),
        Message::tool_result_with_name(
            "read1",
            "read_file",
            json!({"result": "Verification code 0123"}).to_string(),
        ),
    ]
}

fn retry(messages: &[Message], reply: &str) -> bool {
    finalizer_task_focus_requires_retry(messages, reply, 0)
}

#[test]
fn a_completed_read_can_anchor_the_reply_by_its_requested_filename() {
    let messages = turn();
    assert!(!retry(&messages, ANSWER));
    assert!(!retry(&messages, "0123 (from 'sample.txt')."));
    assert!(retry(&messages, "The code is in other_sample.txt."));
    assert!(retry(&messages, "The code is in sample.txt.bak."));
    assert!(retry(&messages, "The code is in .sample.txt."));
    assert!(retry(&messages, "Here is a generic analysis."));
}

#[test]
fn quoted_paths_preserve_leading_dots_and_spaces() {
    for path in [".sample.txt", "sample copy.txt"] {
        let mut messages = turn();
        messages[0] = Message::user(format!("Use read_file on `{path}`."));
        let call = &mut messages[1].tool_calls.as_mut().unwrap()[0];
        call.function.arguments = json!({"path": path}).to_string();
        assert!(!retry(&messages, &format!("0123 (from '{path}').")));
        assert!(retry(&messages, "0123 (from 'sample.txt')."));
    }
}

#[test]
fn a_read_must_match_the_current_request() {
    let mut messages = turn();
    messages[0] = Message::user("Use read_file on another.txt.");
    assert!(retry(&messages, ANSWER));
    messages[0] = Message::user("Use read_file to cross-check sample.txt against my_flag.");
    assert!(retry(&messages, ANSWER));
    messages.push(Message::user(PROMPT));
    assert!(retry(&messages, ANSWER));
}

#[test]
fn incomplete_or_failed_calls_keep_the_existing_focus_check() {
    let mut messages = turn();
    assert!(retry(&messages[..2], ANSWER));
    for (id, name, body) in [
        ("read2", "read_file", r#"{"result":"0123"}"#),
        ("read1", "other", r#"{"result":"0123"}"#),
        ("read1", "read_file", r#"{"error":"Missing file"}"#),
        (
            "read1",
            "read_file",
            r#"{"error":"Truncated","result":"0123"}"#,
        ),
        ("read1", "read_file", "bad result"),
    ] {
        messages[2] = Message::tool_result_with_name(id, name, body);
        assert!(retry(&messages, ANSWER), "{id}, {name}, {body}");
    }
}

#[test]
fn unrelated_or_invalid_tool_arguments_do_not_count() {
    for (name, arguments) in [
        ("other", r#"{"path":"sample.txt"}"#),
        ("read_file", r#"{"path":"wrong.txt"}"#),
        ("read_file", "{}"),
        ("read_file", "invalid"),
    ] {
        let mut messages = turn();
        let call = &mut messages[1].tool_calls.as_mut().unwrap()[0];
        call.function.name = name.into();
        call.function.arguments = arguments.into();
        assert!(retry(&messages, ANSWER), "{name}, {arguments}");
    }
}

#[test]
fn asterisk_emphasis_around_the_filename_is_seen_through() {
    let messages = turn();
    assert!(!retry(&messages, "The code is in **sample.txt**."));
    assert!(!retry(&messages, "The code is in *sample.txt*."));
    // An underscore can begin or end a different file's name.
    for other in [
        "_sample.txt",
        "sample.txt_",
        "_sample.txt_",
        "my_sample.txt",
    ] {
        let answer = format!("The code is in {other}.");
        assert!(retry(&messages, &answer), "{other}");
    }
}

#[test]
fn a_read_result_without_call_id_or_content_does_not_count() {
    let mut messages = turn();
    messages[2].tool_call_id = None;
    assert!(retry(&messages, ANSWER));
    let mut messages = turn();
    messages[2].content = None;
    assert!(retry(&messages, ANSWER));
}

fn lookup(request: &str, path: &str, data: &str) -> Vec<Message> {
    let mut messages = turn();
    messages[0] = Message::user(request);
    let call = &mut messages[1].tool_calls.as_mut().expect("read call")[0];
    call.function.arguments = json!({"path": path}).to_string();
    messages[2].content = Some(json!({"result": data}).to_string());
    messages
}

#[test]
fn a_short_answer_can_be_grounded_in_the_requested_read() {
    let prompt =
        "Use read_file on ./stock.tsv. Which shelf holds item 71? Reply with just the code.";
    let data = "item\tshelf\n170\tRED\n71\tAMBER\n";
    let file = std::env::var_os("TERMINAL_CWD")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().expect("test directory"))
        .join("stock.tsv");
    for path in ["./stock.tsv", &file.to_string_lossy().replace('\\', "/")] {
        let messages = lookup(prompt, path, data);
        for answer in ["AMBER", " AMBER\n"] {
            assert!(!retry(&messages, answer), "{path}: {answer:?}");
        }
        for answer in [
            "RED",
            "AM",
            "BER",
            "amber",
            "AMBER RED",
            "RAIN",
            "It is AMBER.",
        ] {
            assert!(retry(&messages, answer), "{path}: {answer:?}");
        }
    }
    let messages = lookup(
        "Read /reports/key.txt and return only the value.",
        "/reports/key.txt",
        "0123",
    );
    assert!(!retry(&messages, "0123"));
    assert!(retry(&messages, "123"));
}

#[test]
fn a_short_answer_still_needs_a_matching_current_read_and_request() {
    let prompt = "Read ./data/list.txt using read_file. Return only the colour for 27.";
    let data = "27,BLUE\n127,BLACK";
    let mut messages = lookup(prompt, "./data/list.txt", data);
    assert!(!retry(&messages, "BLUE"));
    assert!(retry(&messages, "BLACK"));
    for path in [
        "./other/list.txt",
        "list.txt",
        "./data/list.txt.bak",
        "./Data/list.txt",
    ] {
        assert!(retry(&lookup(prompt, path, data), "BLUE"), "{path}");
    }
    for other in [
        "Read ./data/list.txt using read_file and explain the colour for 27.",
        "Read ./data/list.txt using read_file. Compare with my_flag. Return only the colour.",
        "Read ./data/list.txt using read_file. Reply with just the colour for 9.",
        "Read ./data/list.txt using read_file. Return only the common colour of 27 and 127.",
        "Read ./data/list.txt using read_file. Return only the colour for 027.",
    ] {
        assert!(
            retry(&lookup(other, "./data/list.txt", data), "BLUE"),
            "{other}"
        );
    }
    messages.push(Message::user(prompt));
    assert!(retry(&messages, "BLUE"));
    messages.pop();
    messages[2].tool_call_id = Some("other".into());
    assert!(retry(&messages, "BLUE"));
    messages[2].tool_call_id = Some("read1".into());
    messages[2].content = Some(json!({"error": "partial read", "result": data}).to_string());
    assert!(retry(&messages, "BLUE"));
}

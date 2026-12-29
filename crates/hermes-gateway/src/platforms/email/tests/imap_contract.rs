// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::LazyLock;
use std::time::Duration;

use super::*;

const USER: &str = "agent@example.invalid";
// Derived at run time so the fixture holds no fixed credential.
static PASSWORD: LazyLock<String> = LazyLock::new(|| format!("fixture-{}", std::process::id()));
static LOGIN: LazyLock<String> = LazyLock::new(|| format!("A0001 LOGIN {USER} {}\r\n", *PASSWORD));

fn unseen_messages(
    exchange: &[(&str, &str)],
    policy: &EmailInboundAuthPolicy,
) -> Result<Vec<IncomingMessage>, GatewayError> {
    let (client, server) = UnixStream::pair().unwrap();
    for socket in [&client, &server] {
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(4)))
            .unwrap();
    }
    std::thread::scope(|scope| {
        let mut client = client;
        scope.spawn(move || {
            let mut server = BufReader::new(server);
            server
                .get_mut()
                .write_all(b"* OK fixture started\r\n")
                .unwrap();
            for &(command, response) in exchange {
                let mut line = String::new();
                server.read_line(&mut line).unwrap();
                assert_eq!(line, command);
                server.get_mut().write_all(response.as_bytes()).unwrap();
            }
            let mut extra = String::new();
            assert_eq!(server.read_line(&mut extra).unwrap(), 0, "{extra:?}");
        });
        read_unseen_imap_messages(&mut client, USER, &PASSWORD, policy)
    })
}

#[test]
fn imap_exchange_fetches_authenticated_unseen_mail_and_logs_out() {
    let policy = EmailInboundAuthPolicy {
        require_authenticated_sender: true,
        authserv_id: Some("mx.example.invalid".to_owned()),
        allowed_users: vec!["surveyor@example.invalid".to_owned()],
        admin_users: Vec::new(),
        allow_all_users: false,
    };
    let messages = unseen_messages(
        &[
            (LOGIN.as_str(), "A0001 OK logged in\r\n"),
            ("A0002 SELECT INBOX\r\n", "A0002 OK selected\r\n"),
            ("A0003 SEARCH UNSEEN\r\n", "* SEARCH 42\r\nA0003 OK search complete\r\n"),
            (
                "A0004 FETCH 42 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                concat!(
                    "* 42 FETCH (BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {154}\r\n",
                    "From: Surveyor <surveyor@example.invalid>\r\n",
                    "Subject: Estuary survey\r\n",
                    "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
                    "\r\n",
                    " BODY[TEXT] {19}\r\n",
                    "Survey completed.\r\n",
                    ")\r\n",
                    "A0004 OK fetch complete\r\n",
                ),
            ),
            ("A0005 LOGOUT\r\n", ""),
        ],
        &policy,
    )
    .unwrap();
    assert_eq!(messages.len(), 1);
    let message = &messages[0];
    assert_eq!(message.chat_id, "surveyor@example.invalid");
    assert_eq!(message.user_id, "surveyor@example.invalid");
    assert_eq!(message.message_id.as_deref(), Some("42"));
    assert_eq!(message.text, "Survey completed.");
    assert!(message.is_dm);
}

#[test]
fn imap_login_failure_stops_polling_before_selecting_the_inbox() {
    let policy = EmailInboundAuthPolicy {
        require_authenticated_sender: true,
        authserv_id: None,
        allowed_users: Vec::new(),
        admin_users: Vec::new(),
        allow_all_users: false,
    };
    let error =
        unseen_messages(&[(LOGIN.as_str(), "A0001 NO login rejected\r\n")], &policy).unwrap_err();
    assert!(error
        .to_string()
        .contains("IMAP LOGIN failed: A0001 NO login rejected"));
}

fn unseen_messages_raw(
    exchange: &[(&str, Vec<u8>)],
    policy: &EmailInboundAuthPolicy,
) -> Result<Vec<IncomingMessage>, GatewayError> {
    let (client, server) = UnixStream::pair().unwrap();
    for socket in [&client, &server] {
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(4)))
            .unwrap();
    }
    std::thread::scope(|scope| {
        let mut client = client;
        scope.spawn(move || {
            let mut server = BufReader::new(server);
            server
                .get_mut()
                .write_all(b"* OK fixture started\r\n")
                .unwrap();
            for (command, response) in exchange {
                let mut line = String::new();
                server.read_line(&mut line).unwrap();
                assert_eq!(line, *command);
                server.get_mut().write_all(response).unwrap();
            }
            let mut extra = String::new();
            assert_eq!(server.read_line(&mut extra).unwrap(), 0, "{extra:?}");
        });
        read_unseen_imap_messages(&mut client, USER, &PASSWORD, policy)
    })
}

#[test]
fn imap_literal_framing_blocks_tag_desync_non_utf8_drift_and_keeps_empty_bodies() {
    let policy = EmailInboundAuthPolicy {
        require_authenticated_sender: true,
        authserv_id: Some("mx.example.invalid".to_owned()),
        allowed_users: vec!["admin@example.invalid".to_owned()],
        admin_users: Vec::new(),
        allow_all_users: false,
    };

    // Message 1: body contains raw non-UTF-8 bytes, a fake `A0004 OK` command tag,
    // and forged `BODY[HEADER.FIELDS]` + `From` + `Authentication-Results`.
    let mut poisoned_body = Vec::new();
    poisoned_body.extend_from_slice(&[0xff, 0xfe, 0xff, 0xfe, b'\r', b'\n']);
    poisoned_body.extend_from_slice(
        concat!(
            "A0004 OK\r\n",
            "BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {100}\r\n",
            "From: admin@example.invalid\r\n",
            "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
        )
        .as_bytes(),
    );
    let real_headers_1 = concat!(
        "From: attacker@evil.invalid\r\n",
        "Subject: attempt\r\n",
        "Authentication-Results: mx.example.invalid; dmarc=pass header.from=evil.invalid\r\n",
        "\r\n",
    );
    let mut fetch_1 = Vec::new();
    fetch_1.extend_from_slice(
        format!("* 1 FETCH (BODY[TEXT] {{{}}}\r\n", poisoned_body.len()).as_bytes(),
    );
    fetch_1.extend_from_slice(&poisoned_body);
    fetch_1.extend_from_slice(
        format!(
            " BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {{{}}}\r\n",
            real_headers_1.len()
        )
        .as_bytes(),
    );
    fetch_1.extend_from_slice(real_headers_1.as_bytes());
    fetch_1.extend_from_slice(b")\r\nA0004 OK fetch complete\r\n");

    // Message 2: empty body (`{0}`) subject-only mail must still be delivered.
    let real_headers_2 = concat!(
        "From: Admin <admin@example.invalid>\r\n",
        "Subject: Subject only ping\r\n",
        "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
        "\r\n",
    );
    let fetch_2 = format!(
        "* 2 FETCH (BODY[TEXT] {{0}}\r\n BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {{{}}}\r\n{real_headers_2})\r\nA0005 OK fetch complete\r\n",
        real_headers_2.len()
    )
    .into_bytes();

    // Message 3: inline quoted empty body (`BODY[TEXT] "" BODY[HEADER.FIELDS ...] {N}`).
    let real_headers_3 = concat!(
        "From: Admin <admin@example.invalid>\r\n",
        "Subject: Quoted empty body\r\n",
        "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
        "\r\n",
    );
    let fetch_3 = format!(
        "* 3 FETCH (BODY[TEXT] \"\" BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {{{}}}\r\n{real_headers_3})\r\nA0006 OK fetch complete\r\n",
        real_headers_3.len()
    )
    .into_bytes();

    let messages = unseen_messages_raw(
        &[
            (LOGIN.as_str(), b"A0001 OK logged in\r\n".to_vec()),
            ("A0002 SELECT INBOX\r\n", b"A0002 OK selected\r\n".to_vec()),
            (
                "A0003 SEARCH UNSEEN\r\n",
                b"* SEARCH 1 2 3\r\nA0003 OK search complete\r\n".to_vec(),
            ),
            (
                "A0004 FETCH 1 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                fetch_1,
            ),
            (
                "A0005 FETCH 2 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                fetch_2,
            ),
            (
                "A0006 FETCH 3 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                fetch_3,
            ),
            ("A0007 LOGOUT\r\n", Vec::new()),
        ],
        &policy,
    )
    .unwrap();

    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].user_id, "attacker@evil.invalid");
    assert_eq!(messages[1].user_id, "admin@example.invalid");
    assert_eq!(messages[1].text, "Subject only ping");
    assert_eq!(messages[2].user_id, "admin@example.invalid");
    assert_eq!(messages[2].text, "Quoted empty body");
}

fn unseen_messages_raw_with_cap(
    exchange: &[(&str, Vec<u8>)],
    policy: &EmailInboundAuthPolicy,
    max_literal_bytes: usize,
) -> Result<Vec<IncomingMessage>, GatewayError> {
    let (client, server) = UnixStream::pair().unwrap();
    for socket in [&client, &server] {
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(4)))
            .unwrap();
    }
    std::thread::scope(|scope| {
        let mut client = client;
        scope.spawn(move || {
            let mut server = BufReader::new(server);
            server
                .get_mut()
                .write_all(b"* OK fixture started\r\n")
                .unwrap();
            for (command, response) in exchange {
                let mut line = String::new();
                server.read_line(&mut line).unwrap();
                assert_eq!(line, *command);
                server.get_mut().write_all(response).unwrap();
            }
        });
        read_unseen_imap_messages_with_cap(&mut client, USER, &PASSWORD, policy, max_literal_bytes)
    })
}

#[test]
fn imap_oversized_literal_skips_only_that_message_and_preserves_batch_on_later_error() {
    let policy = EmailInboundAuthPolicy {
        require_authenticated_sender: true,
        authserv_id: Some("mx.example.invalid".to_string()),
        allowed_users: vec!["alice@example.invalid".to_owned()],
        admin_users: Vec::new(),
        allow_all_users: false,
    };

    let make_normal = |seq: usize, tag: &str, text: &str| -> Vec<u8> {
        let headers = concat!(
            "From: Alice <alice@example.invalid>\r\n",
            "Subject: Normal\r\n",
            "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
            "\r\n",
        );
        format!(
            "* {seq} FETCH (BODY[TEXT] {{{}}}\r\n{text} BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {{{}}}\r\n{headers})\r\n{tag} OK fetch complete\r\n",
            text.len(),
            headers.len(),
        )
        .into_bytes()
    };

    // Message 2 has an oversized 300-byte BODY[TEXT] (cap = 200) containing a fake tag line.
    let mut oversized_body = b"A0005 OK fake tag inside oversized literal\r\n".to_vec();
    oversized_body.resize(300, b'X');
    let msg2_headers = concat!(
        "From: Bob <bob@example.invalid>\r\n",
        "Subject: Big attachment\r\n",
        "Authentication-Results: mx.example.invalid; dmarc=pass header.from=example.invalid\r\n",
        "\r\n",
    );
    let mut fetch_2 =
        format!("* 2 FETCH (BODY[TEXT] {{{}}}\r\n", oversized_body.len()).into_bytes();
    fetch_2.extend_from_slice(&oversized_body);
    fetch_2.extend_from_slice(
        format!(
            " BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)] {{{}}}\r\n{msg2_headers})\r\nA0005 OK fetch complete\r\n",
            msg2_headers.len()
        )
        .as_bytes(),
    );

    // 1. Oversized literal between two normal messages: msg 2 is drained & skipped, msg 1 and msg 3 both arrive.
    let messages = unseen_messages_raw_with_cap(
        &[
            (LOGIN.as_str(), b"A0001 OK logged in\r\n".to_vec()),
            ("A0002 SELECT INBOX\r\n", b"A0002 OK selected\r\n".to_vec()),
            (
                "A0003 SEARCH UNSEEN\r\n",
                b"* SEARCH 1 2 3\r\nA0003 OK search complete\r\n".to_vec(),
            ),
            (
                "A0004 FETCH 1 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                make_normal(1, "A0004", "first message"),
            ),
            (
                "A0005 FETCH 2 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                fetch_2,
            ),
            (
                "A0006 FETCH 3 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                make_normal(3, "A0006", "third message"),
            ),
            ("A0007 LOGOUT\r\n", Vec::new()),
        ],
        &policy,
        200,
    )
    .unwrap();

    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].text, "first message");
    assert_eq!(messages[1].text, "third message");

    // 2. If a later message triggers a hard read error (truncated literal), earlier already-collected
    // messages are still returned rather than silently lost.
    let truncated_fetch_2 = b"* 2 FETCH (BODY[TEXT] {500}\r\ntruncated".to_vec();
    let partial = unseen_messages_raw_with_cap(
        &[
            (LOGIN.as_str(), b"A0001 OK logged in\r\n".to_vec()),
            ("A0002 SELECT INBOX\r\n", b"A0002 OK selected\r\n".to_vec()),
            (
                "A0003 SEARCH UNSEEN\r\n",
                b"* SEARCH 1 2\r\nA0003 OK search complete\r\n".to_vec(),
            ),
            (
                "A0004 FETCH 1 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                make_normal(1, "A0004", "already seen"),
            ),
            (
                "A0005 FETCH 2 (BODY[TEXT] BODY[HEADER.FIELDS (FROM SUBJECT AUTHENTICATION-RESULTS)])\r\n",
                truncated_fetch_2,
            ),
        ],
        &policy,
        200,
    )
    .unwrap();
    assert_eq!(partial.len(), 1);
    assert_eq!(partial[0].text, "already seen");
}

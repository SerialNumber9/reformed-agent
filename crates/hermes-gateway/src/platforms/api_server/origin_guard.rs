// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

//! Host and Origin check for requests to a server that has no auth token.
//!
//! A web page can make the user's browser send requests to a loopback server,
//! directly or through a name that resolves to loopback. Clients that are not
//! browsers normally send no `Origin`, and pass when `Host`, if present, names
//! this machine.

use std::net::IpAddr;

use url::{Host, Url};

use super::peer_owner::ip_is_network_accessible;

fn header_values<'a>(headers: &'a str, name: &str) -> Vec<&'a str> {
    headers
        .lines()
        .filter_map(|line| {
            let (header_name, value) = line.split_once(':')?;
            header_name
                .trim()
                .eq_ignore_ascii_case(name)
                .then_some(value.trim())
        })
        .collect()
}

fn has_valid_authority_syntax(raw: &str) -> bool {
    if raw.is_empty()
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
        || raw.contains(['@', '?', '#', '\\'])
    {
        return false;
    }
    // Reject trailing colon without port (e.g. `localhost:`) or port 0 (`localhost:0`).
    let authority = raw.split_once("://").map_or(raw, |(_, rest)| rest);
    if authority.contains('/') {
        return false;
    }
    let port_part = if let Some(after_bracket) = authority.strip_prefix('[') {
        after_bracket
            .split_once(']')
            .and_then(|(_, rest)| rest.strip_prefix(':'))
    } else {
        authority.rsplit_once(':').map(|(_, p)| p)
    };
    if let Some(port) = port_part {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if port.parse::<u16>().ok().filter(|&p| p != 0).is_none() {
            return false;
        }
    }
    true
}

fn is_loopback_url(raw: &str) -> bool {
    if !has_valid_authority_syntax(raw) {
        return false;
    }
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || url.port() == Some(0)
    {
        return false;
    }
    url.host().is_some_and(|host| match host {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(ip) => !ip_is_network_accessible(IpAddr::V4(ip)),
        Host::Ipv6(ip) => !ip_is_network_accessible(IpAddr::V6(ip)),
    })
}

/// Returns the name of the header that makes a tokenless request unacceptable.
pub(super) fn refused_header(headers: &str) -> Option<&'static str> {
    let hosts = header_values(headers, "Host");
    if hosts.len() > 1
        || hosts
            .first()
            .is_some_and(|host| host.contains("://") || !is_loopback_url(&format!("http://{host}")))
    {
        return Some("Host");
    }
    let origins = header_values(headers, "Origin");
    if origins.len() > 1
        || origins
            .first()
            .is_some_and(|origin| !is_loopback_url(origin))
    {
        return Some("Origin");
    }
    None
}

/// Explains a refusal without repeating the value that the client sent.
pub(super) fn refusal_message(header: &str) -> String {
    format!(
        "Refused because of the {header} header. Without an auth token this server accepts only requests addressed to localhost or a loopback IP address, and none from other web origins. Set platforms.api_server.auth_token in config.yaml to let in a client that can send it as a Bearer token. Web pages on other origins still cannot connect, because this server does not answer CORS preflight requests."
    )
}

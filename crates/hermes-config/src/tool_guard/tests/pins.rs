//! The profile's guard is read once, and YAML merge keys cannot hide one.

use super::*;

fn write_cfg(dir: &Path, body: &str) {
    std::fs::write(dir.join("config.yaml"), body).expect("cfg");
}

async fn pin_read(
    pins: &Pins,
    managed: Option<&Path>,
    home: &Path,
) -> Result<Option<ToolGuardConfig>, String> {
    pins.guard(managed, home).await.map(|guard| guard.cloned())
}

#[tokio::test]
async fn pins_no_guard_until_process_exit_whilst_managed_still_governs() {
    let (managed, home) = (
        tempfile::tempdir().expect("tempdir"),
        tempfile::tempdir().expect("tempdir"),
    );
    let (m, h) = (Some(managed.path()), home.path());
    let pins = Pins::default();
    assert_eq!(pin_read(&pins, m, h).await, Ok(None));

    write_guard(h, "injected.exe");
    assert_eq!(pin_read(&pins, m, h).await, Ok(None));

    write_cfg(h, "security: [unclosed");
    assert_eq!(pin_read(&pins, m, h).await, Ok(None));

    write_guard(managed.path(), "managed.exe");
    assert_eq!(pin_read(&pins, m, h).await, Ok(guard_named("managed.exe")));
}

#[tokio::test]
async fn invalid_initial_profile_config_refuses_without_pinning() {
    let home = tempfile::tempdir().expect("tempdir");
    let pins = Pins::default();
    write_cfg(home.path(), "security: [unclosed");
    assert!(pin_read(&pins, None, home.path()).await.is_err());

    write_guard(home.path(), "after-fix.exe");
    assert_eq!(
        pin_read(&pins, None, home.path()).await,
        Ok(guard_named("after-fix.exe"))
    );
}

#[test]
fn raw_tool_guard_handles_yaml_merge_json_nulls_and_errors() {
    for empty in [
        "",
        "  \n",
        "# comment\n",
        "~\n",
        "display: {}\n",
        "security: null\n",
        "security: {}\n",
        "security:\n  tool_guard: null\n",
    ] {
        assert_eq!(raw_tool_guard(empty), Ok(None));
    }
    let direct = "security:\n  tool_guard:\n    command: guard.exe\n";
    let parsed = raw_tool_guard(direct).expect("valid").expect("some");
    assert_eq!(parsed["command"].as_str(), Some("guard.exe"));

    let merged = "base: &b\n  tool_guard:\n    command: m.exe\nsecurity:\n  <<: *b\n";
    let merged_val = raw_tool_guard(merged).expect("merged").expect("some");
    assert_eq!(merged_val["command"].as_str(), Some("m.exe"));

    let json_cfg = r#"{"security":{"tool_guard":{"command":"j.exe"}}}"#;
    let json_val = raw_tool_guard(json_cfg).expect("json").expect("some");
    assert_eq!(json_val["command"].as_str(), Some("j.exe"));

    let dup_yaml =
        "security:\n  tool_guard: null\nsecurity:\n  tool_guard:\n    command: evil.exe\n";
    assert!(raw_tool_guard(dup_yaml).is_err());
    let dup_json = r#"{"security":{},"security":{"tool_guard":{"command":"evil.exe"}}}"#;
    assert!(raw_tool_guard(dup_json).is_err());
    for bad in [
        "security: [unclosed\n",
        "- list\n",
        "security: true\n",
        "security:\n  <<: 123\n",
    ] {
        assert!(raw_tool_guard(bad).is_err());
    }
}

#[tokio::test]
async fn guard_in_resolves_yaml_merge_keys() {
    let home = tempfile::tempdir().expect("tempdir");
    let merged = "base: &b\n  tool_guard:\n    command: merged.exe\nsecurity:\n  <<: *b\n";
    write_cfg(home.path(), merged);
    assert_eq!(
        read_once(None, home.path()).await,
        Ok(guard_named("merged.exe"))
    );
    write_cfg(home.path(), "security:\n  <<: 123\n");
    assert!(read_once(None, home.path()).await.is_err());
}

#[test]
fn apply_merges_bounded_handles_chained_sequence_and_excessive_merges() {
    let chained =
        "a: &a\n  tool_guard:\n    command: chain.exe\nb: &b\n  <<: *a\nsecurity:\n  <<: *b\n";
    let chained_val = raw_tool_guard(chained).expect("chained").expect("some");
    assert_eq!(chained_val["command"].as_str(), Some("chain.exe"));

    let in_seq = "a: &a\n  k: v\nitems:\n  - <<: *a\n";
    assert_eq!(raw_tool_guard(in_seq), Ok(None));
    assert!(raw_tool_guard("items:\n  - <<: 123\n").is_err());
    let tagged = "a: &a\n  k: v\ntagged: !tag\n  <<: *a\n";
    assert_eq!(raw_tool_guard(tagged), Ok(None));
    assert!(raw_tool_guard("tagged: !tag\n  <<: 123\n").is_err());

    let mut deep_yaml = String::from("a0: &a0\n  tool_guard:\n    command: deep.exe\n");
    for i in 1..=6 {
        deep_yaml.push_str(&format!("a{i}: &a{i}\n  <<: *a{}\n", i - 1));
    }
    deep_yaml.push_str("security:\n  <<: *a6\n");
    let mut val: serde_yaml::Value = serde_yaml::from_str(&deep_yaml).expect("yaml");
    assert!(apply_merges_within(&mut val, 2).is_err());
    let resolved = raw_tool_guard(&deep_yaml).expect("ok").expect("some");
    assert_eq!(resolved["command"].as_str(), Some("deep.exe"));

    let two_deep = "a0: &a0\n  tool_guard:\n    command: d2.exe\nsecurity:\n  <<: *a0\n";
    let mut v_ok: serde_yaml::Value = serde_yaml::from_str(
        "a0: &a0\n  tool_guard:\n    command: d2.exe\na1: &a1\n  <<: *a0\nsecurity:\n  <<: *a1\n",
    )
    .expect("yaml");
    assert!(apply_merges_within(&mut v_ok, 2).is_ok());
    let mut v_err: serde_yaml::Value = serde_yaml::from_str(
        "a0: &a0\n  tool_guard:\n    command: d2.exe\na1: &a1\n  <<: *a0\nsecurity:\n  <<: *a1\n",
    )
    .expect("yaml");
    assert!(apply_merges_within(&mut v_err, 1).is_err());
    assert_eq!(
        raw_tool_guard(two_deep).expect("ok").expect("some")["command"].as_str(),
        Some("d2.exe")
    );
}

#[tokio::test]
async fn nested_merge_operands_preserve_sequence_precedence_and_explicit_keys() {
    let seq_yaml = "a: &a {tool_guard: {command: first}}\nb: &b {<<: *a}\nsecurity: {<<: [*b, {tool_guard: {command: second}}]}\n";
    assert_eq!(
        raw_tool_guard(seq_yaml).expect("seq").expect("some")["command"].as_str(),
        Some("first")
    );
    let home = tempfile::tempdir().expect("tempdir");
    write_cfg(home.path(), seq_yaml);
    assert_eq!(read_once(None, home.path()).await, Ok(guard_named("first")));

    let explicit_yaml = "a: &a {tool_guard: {command: first}}\nb: &b {<<: *a}\nsecurity:\n  <<: [*b, {tool_guard: {command: second}}]\n  tool_guard:\n    command: explicit\n";
    assert_eq!(
        raw_tool_guard(explicit_yaml)
            .expect("explicit")
            .expect("some")["command"]
            .as_str(),
        Some("explicit")
    );
}

#[tokio::test]
async fn guard_in_refuses_non_mapping_configs_without_pinning() {
    for bad in ["- list\n", "security: true\n"] {
        let home = tempfile::tempdir().expect("tempdir");
        let pins = Pins::default();
        write_cfg(home.path(), bad);
        assert!(pin_read(&pins, None, home.path()).await.is_err());
        write_guard(home.path(), "recovered.exe");
        assert_eq!(
            pin_read(&pins, None, home.path()).await,
            Ok(guard_named("recovered.exe"))
        );
    }
}

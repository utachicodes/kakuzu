//! Guard rails for `.github/scripts/release-mode.sh`, which decides
//! whether a Release workflow run may publish to crates.io.
#![cfg(unix)]

use std::process::Command;

/// Run the script with only the given variables; `Ok((dry_run, tag))`
/// when it allows the run.
fn mode(vars: &[(&str, &str)]) -> Result<(String, String), String> {
    let output = Command::new("bash")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/.github/scripts/release-mode.sh"
        ))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .envs(vars.iter().copied())
        .output()
        .expect("bash runs");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let stdout = String::from_utf8(output.stdout).expect("utf-8 output");
    let value = |key: &str| {
        stdout
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .expect("script prints every key")
            .to_string()
    };
    Ok((value("dry_run="), value("tag=")))
}

fn dispatch(reference: &str, dry_run: &str, tag: &str) -> Result<(String, String), String> {
    mode(&[
        ("EVENT_NAME", "workflow_dispatch"),
        ("REF", reference),
        ("REF_TYPE", "branch"),
        ("REF_NAME", "main"),
        ("INPUT_DRY_RUN", dry_run),
        ("INPUT_TAG", tag),
    ])
}

fn allowed(dry_run: &str, tag: &str) -> Result<(String, String), String> {
    Ok((dry_run.to_string(), tag.to_string()))
}

#[test]
fn tag_push_publishes() {
    let result = mode(&[
        ("EVENT_NAME", "push"),
        ("REF_TYPE", "tag"),
        ("REF_NAME", "v0.1.0"),
    ]);
    assert_eq!(result, allowed("false", "v0.1.0"));
}

#[test]
fn branch_push_is_refused() {
    let result = mode(&[
        ("EVENT_NAME", "push"),
        ("REF_TYPE", "branch"),
        ("REF_NAME", "v0.1.0"),
    ]);
    assert!(result.is_err());
}

#[test]
fn dispatch_from_main_with_a_tag_publishes() {
    assert_eq!(
        dispatch("refs/heads/main", "false", "v0.1.0"),
        allowed("false", "v0.1.0")
    );
}

#[test]
fn dispatch_without_a_tag_never_publishes() {
    let error = dispatch("refs/heads/main", "false", "").unwrap_err();
    assert!(error.contains("needs the tag input"), "{error}");
}

#[test]
fn dispatch_off_main_never_publishes() {
    for reference in ["refs/heads/feature", "refs/tags/v0.1.0", ""] {
        assert!(
            dispatch(reference, "false", "v0.1.0").is_err(),
            "{reference}"
        );
    }
}

#[test]
fn dispatch_defaults_to_a_rehearsal() {
    assert_eq!(dispatch("refs/heads/feature", "", ""), allowed("true", ""));
    assert_eq!(
        dispatch("refs/heads/main", "true", "v0.1.0"),
        allowed("true", "v0.1.0")
    );
}

#[test]
fn rehearsal_on_a_tag_ref_checks_that_tag() {
    let result = mode(&[
        ("EVENT_NAME", "workflow_dispatch"),
        ("REF_TYPE", "tag"),
        ("REF_NAME", "v0.2.0"),
    ]);
    assert_eq!(result, allowed("true", "v0.2.0"));
}

#[test]
fn only_release_tags_are_accepted() {
    for tag in [
        "main",
        "0.1.0",
        "v0.1",
        "v0.1.0 ",
        "v0.1.0\nevil",
        "v0.1.0;id",
        "refs/tags/v0.1.0",
    ] {
        assert!(
            dispatch("refs/heads/main", "false", tag).is_err(),
            "{tag:?}"
        );
    }
    assert!(dispatch("refs/heads/main", "false", "v1.0.0-rc.1").is_ok());
}

#[test]
fn unknown_events_and_values_are_refused() {
    assert!(mode(&[("EVENT_NAME", "pull_request")]).is_err());
    assert!(mode(&[]).is_err());
    assert!(dispatch("refs/heads/main", "False", "v0.1.0").is_err());
}

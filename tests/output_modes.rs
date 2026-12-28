//! Subprocess tests for global output flags: structured help, version output,
//! shell completions, and usage errors. Every command here is purely local.

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::process::Output;
use tempfile::TempDir;

fn run(args: &[&str]) -> Output {
    let tmp = TempDir::new().expect("tempdir");
    cargo_bin_cmd!("plue")
        .args(args)
        .env("XDG_CONFIG_HOME", tmp.path())
        .env("HOME", tmp.path())
        .env_remove("CLICOLOR_FORCE")
        .current_dir(tmp.path())
        .output()
        .unwrap_or_else(|e| panic!("failed to run plue {args:?}: {e}"))
}

fn stdout_ok(args: &[&str]) -> String {
    let out = run(args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?} failed: {stderr}");
    assert!(stderr.is_empty(), "{args:?} wrote to stderr: {stderr}");
    String::from_utf8(out.stdout).expect("stdout should be UTF-8")
}

fn json_ok(args: &[&str]) -> Value {
    let stdout = stdout_ok(args);
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{args:?}: {e}\nstdout: {stdout}"))
}

fn strings<'a>(items: &'a Value, key: &str) -> Vec<&'a str> {
    items
        .as_array()
        .expect("expected an array")
        .iter()
        .map(|item| item[key].as_str().expect("expected a string"))
        .collect()
}

#[test]
fn json_help_describes_root_command() {
    let help = json_ok(&["--json", "--help"]);
    assert_eq!(help["name"], "plue");

    let commands = strings(&help["subcommands"], "name");
    for expected in ["status", "repo", "config", "completion"] {
        assert!(commands.contains(&expected), "commands: {commands:?}");
    }
    let flags = strings(&help["options"], "flag");
    for expected in ["--json", "--toon", "--no-color"] {
        assert!(flags.contains(&expected), "flags: {flags:?}");
    }
}

#[test]
fn json_help_targets_subcommand_regardless_of_flag_position() {
    let expected = json_ok(&["--json", "completion", "--help"]);
    assert_eq!(expected["name"], "completion");
    let mut shells = strings(&expected["subcommands"], "name");
    shells.sort_unstable();
    assert_eq!(shells, ["bash", "fish", "zsh"]);

    assert_eq!(json_ok(&["completion", "--json", "--help"]), expected);
    assert_eq!(json_ok(&["completion", "--help", "--json"]), expected);
}

#[test]
fn json_help_takes_precedence_over_toon_in_either_order() {
    let expected = json_ok(&["--json", "completion", "zsh", "--help"]);
    assert_eq!(expected["name"], "zsh");
    assert_eq!(expected["about"], "Generate zsh completions");

    for flags in [["--json", "--toon"], ["--toon", "--json"]] {
        let args = [flags[0], flags[1], "completion", "zsh", "--help"];
        assert_eq!(json_ok(&args), expected, "args: {args:?}");
    }
}

#[test]
fn toon_help_is_distinct_from_plain_help() {
    let plain = stdout_ok(&["completion", "fish", "--help"]);
    assert!(plain.contains("Usage:"), "plain: {plain}");

    let toon = stdout_ok(&["--toon", "completion", "fish", "--help"]);
    assert!(toon.contains("name:fish"), "toon: {toon}");
    assert!(
        toon.contains("about:\"Generate fish completions\""),
        "toon: {toon}"
    );
    assert!(!toon.contains("Usage:"), "toon: {toon}");
}

#[test]
fn version_stays_plain_text_with_structured_flags() {
    let expected = format!("plue {}\n", env!("CARGO_PKG_VERSION"));
    for args in [
        &["--version"][..],
        &["--json", "--version"],
        &["--toon", "--version"],
    ] {
        assert_eq!(stdout_ok(args), expected, "args: {args:?}");
    }
}

#[test]
fn completion_scripts_are_shell_specific_and_ignore_output_flags() {
    for (shell, marker) in [
        ("bash", "complete -F _plue"),
        ("zsh", "#compdef plue"),
        ("fish", "complete -c plue"),
    ] {
        let script = stdout_ok(&["completion", shell]);
        for expected in [marker, "ssh-key", "no-color"] {
            assert!(script.contains(expected), "{shell} lacks {expected:?}");
        }
        // A bare --json must not consume the following shell name as its value.
        assert_eq!(stdout_ok(&["completion", "--json", shell]), script);
        assert_eq!(stdout_ok(&["--toon=name", "completion", shell]), script);
    }
}

#[test]
fn usage_errors_exit_two_and_keep_stdout_clean() {
    for (args, offender) in [
        (&["--json", "completion", "tcsh"][..], "tcsh"),
        (&["--toon", "no-such-command"], "no-such-command"),
        (&["completion", "bash", "--no-such-flag"], "--no-such-flag"),
    ] {
        let out = run(args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(out.stdout.is_empty(), "{args:?} wrote to stdout");
        assert!(stderr.contains(offender), "{args:?}: {stderr}");
    }
}

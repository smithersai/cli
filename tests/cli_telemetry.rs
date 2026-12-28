use assert_cmd::{cargo::cargo_bin_cmd, Command};
use mockito::{Matcher, Server};
use serde_json::json;
use std::fs;
use tempfile::TempDir;

fn command(home: &TempDir, server: &Server) -> Command {
    let dir = home.path().join("plue");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("config.yml"),
        format!("api_url: {}/api/\n", server.url()),
    )
    .unwrap();
    let mut cmd = cargo_bin_cmd!("plue");
    cmd.current_dir(home.path())
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("PLUE_TEST_CREDENTIAL_STORE_FILE", home.path().join("store"))
        .env("PLUE_TOKEN", "local-fixture")
        .env_remove("PLUE_TELEMETRY")
        .env_remove("DO_NOT_TRACK")
        .env("NO_PROXY", "*");
    cmd
}

fn expected(command: &str, kind: &str) -> Matcher {
    Matcher::Json(json!({
        "client": "cli",
        "version": env!("CARGO_PKG_VERSION"),
        "error": { "type": kind, "message": "Command failed" },
        "context": { "command": command, "os": std::env::consts::OS, "arch": std::env::consts::ARCH }
    }))
}

#[test]
fn a_failed_report_preserves_the_local_diagnostic_and_exit_code() {
    let home = TempDir::new().unwrap();
    let mut server = Server::new();
    let args = [
        "api",
        "/private-path",
        "-H",
        "X-Example:private",
        "-f",
        "private-value",
    ];
    let baseline = command(&home, &server).args(args).output().unwrap();
    let report = server
        .mock("POST", "/api/telemetry/errors")
        .match_header("authorization", Matcher::Missing)
        .match_header("x-example", Matcher::Missing)
        .match_body(expected("api", "command"))
        .with_status(503)
        .expect(1)
        .create();
    let output = command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .args(args)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(baseline.status, output.status);
    assert_eq!(baseline.stdout, output.stdout);
    assert_eq!(baseline.stderr, output.stderr);
    assert!(String::from_utf8_lossy(&output.stderr).contains("private-value"));
    report.assert();
}

#[test]
fn privacy_preferences_parse_errors_and_success_skip_reporting() {
    let home = TempDir::new().unwrap();
    let mut server = Server::new();
    let report = server
        .mock("POST", "/api/telemetry/errors")
        .expect(0)
        .create();
    let args = ["api", "/test", "-f", "invalid"];
    command(&home, &server).args(args).assert().failure();
    command(&home, &server)
        .env("PLUE_TELEMETRY", "yes")
        .args(args)
        .assert()
        .failure();
    command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .env("DO_NOT_TRACK", "1")
        .args(args)
        .assert()
        .failure();
    command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .arg("--invalid")
        .assert()
        .failure();
    command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .arg("--help")
        .assert()
        .success();
    command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .args(["completion", "bash"])
        .assert()
        .success();
    report.assert();
}

#[test]
fn typed_api_failure_excludes_server_text_and_refuses_redirects() {
    let home = TempDir::new().unwrap();
    let mut server = Server::new();
    let target = format!("{}/redirected", server.url());
    let api = server
        .mock("GET", Matcher::Regex("^/api/+user/repos".into()))
        .with_status(429)
        .with_body("private upstream message")
        .create();
    let report = server
        .mock("POST", "/api/telemetry/errors")
        .match_header("authorization", Matcher::Missing)
        .match_body(expected("repo", "api_rate_limit"))
        .with_status(307)
        .with_header("location", &target)
        .create();
    let redirect = server.mock("POST", "/redirected").expect(0).create();
    let output = command(&home, &server)
        .env("PLUE_TELEMETRY", "1")
        .args(["repo", "list"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("private upstream message"));
    api.assert();
    report.assert();
    redirect.assert();
}

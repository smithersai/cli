use std::time::Duration;

use anyhow::Error;
use reqwest::{redirect::Policy, Url};
use serde_json::{json, Value};

use crate::{api_client::ApiError, config::Config};

/// Error reporting is opt-in. A process-wide privacy preference takes priority.
pub fn enabled() -> bool {
    std::env::var_os("DO_NOT_TRACK").is_none()
        && std::env::var("PLUE_TELEMETRY").as_deref() == Ok("1")
}

fn category(error: &Error) -> &'static str {
    if let Some(api) = error.downcast_ref::<ApiError>() {
        return match api.status {
            401 | 403 => "api_access",
            404 => "api_not_found",
            429 => "api_rate_limit",
            400..=499 => "api_client",
            500..=599 => "api_server",
            _ => "api_other",
        };
    }
    if let Some(request) = error.downcast_ref::<reqwest::Error>() {
        return if request.is_timeout() {
            "timeout"
        } else if request.is_body() {
            "body"
        } else if request.is_decode() {
            "decode"
        } else {
            "transport"
        };
    }
    if error.is::<std::io::Error>() {
        return "io";
    }
    "command"
}

fn payload(error: &Error, command: &str) -> Value {
    // Library callers may still supply a full command line. Only accept an
    // exact known name. Never format the error or walk its display strings.
    let name = match command {
        "auth" | "beta" | "repo" | "issue" | "land" | "change" | "bookmark" | "run"
        | "workflow" | "agent" | "search" | "label" | "release" | "secret" | "variable"
        | "ssh-key" | "config" | "status" | "completion" | "api" => command,
        _ => "unknown",
    };
    json!({
        "client": "cli",
        "version": env!("CARGO_PKG_VERSION"),
        "error": { "message": "Command failed", "type": category(error) },
        "context": {
            "command": name,
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
        }
    })
}

fn endpoint(base: &str) -> Option<Url> {
    let url = Url::parse(&format!("{}/telemetry/errors", base.trim_end_matches('/'))).ok()?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || (local && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    Some(url)
}

/// Send at most one unauthenticated report. The original command owns stderr
/// and the exit code, even when the configured receiver is unavailable.
pub fn report_error(config: &Config, error: &Error, command: &str) {
    if !enabled() {
        return;
    }
    let Some(url) = endpoint(&config.api_url) else {
        return;
    };
    let Ok(client) = reqwest::blocking::Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(2))
        .build()
    else {
        return;
    };
    let _ = client.post(url).json(&payload(error, command)).send();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fixed_names_and_categories_cross_the_reporting_boundary() {
        for (status, kind) in [
            (401, "api_access"),
            (403, "api_access"),
            (404, "api_not_found"),
            (429, "api_rate_limit"),
            (422, "api_client"),
            (503, "api_server"),
            (302, "api_other"),
        ] {
            let error = Error::new(ApiError {
                status,
                message: "private response".into(),
            })
            .context("private context");
            let data = payload(&error, "plue secret set private");
            assert_eq!(data["error"]["type"], kind);
            assert_eq!(data["context"]["command"], "unknown");
            assert!(!data.to_string().contains("private"));
        }
        assert_eq!(
            category(&std::io::Error::other("private path").into()),
            "io"
        );
    }

    #[test]
    fn preserve_api_prefix_and_decline_ambiguous_destinations() {
        for base in [
            "https://example.org/api/",
            "http://localhost:8080/api/",
            "http://[::1]/api/",
        ] {
            assert_eq!(endpoint(base).unwrap().path(), "/api/telemetry/errors");
        }
        for base in [
            "",
            "http://example.org",
            "https://name@example.org",
            "https://example.org/api?x=y",
            "https://example.org/api#other",
            "file:///tmp",
        ] {
            assert!(endpoint(base).is_none(), "{base}");
        }
    }
}

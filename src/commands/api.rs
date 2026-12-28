use anyhow::{Context, Result};
use clap::Args;

use crate::config::Config;
use crate::output::OutputFormat;
use plue::api_client::ApiClient;

/// Make raw API calls to the Plue server.
#[derive(Args)]
pub struct ApiArgs {
    /// HTTP method (GET, POST, PUT, PATCH, DELETE)
    #[arg(short = 'X', long = "method", default_value = "GET")]
    method: String,

    /// API endpoint path (e.g. /repos/owner/name)
    endpoint: String,

    /// Add a body field (key=value). Values parse as JSON, falling back to plain text.
    /// Repeat for multiple fields. Quote JSON strings explicitly, e.g. -f 'code="42"'.
    #[arg(short = 'f', long = "field")]
    fields: Vec<String>,

    /// Add a request header (key:value). Repeat for multiple headers.
    #[arg(short = 'H', long = "header")]
    headers: Vec<String>,
}

fn request_body(fields: &[String]) -> Result<Option<serde_json::Value>> {
    if fields.is_empty() {
        return Ok(None);
    }

    let mut body = serde_json::Map::new();
    for field in fields {
        let (key, raw) = field
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("field must be in key=value format: {field}"))?;
        let value = serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::from(raw));
        body.insert(key.to_owned(), value);
    }
    Ok(Some(serde_json::Value::Object(body)))
}

pub fn run(args: ApiArgs, format: OutputFormat) -> Result<()> {
    let method = args.method.to_uppercase();
    let valid_methods = ["GET", "POST", "PUT", "PATCH", "DELETE"];
    if !valid_methods.contains(&method.as_str()) {
        anyhow::bail!(
            "invalid HTTP method '{}'; expected one of: {}",
            args.method,
            valid_methods.join(", ")
        );
    }

    if !args.endpoint.starts_with('/') {
        anyhow::bail!("endpoint must begin with '/'");
    }

    let body = request_body(&args.fields)?;

    // Parse -H key:value headers
    let extra_headers: Vec<(String, String)> = args
        .headers
        .iter()
        .map(|h| {
            h.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .ok_or_else(|| anyhow::anyhow!("header must be in key:value format: {h}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let config = Config::load().context("failed to load config")?;
    let client = ApiClient::from_config(&config)?;

    let resp = client.raw_request(&method, &args.endpoint, &extra_headers, body)?;

    // Try to format as JSON if the response body is JSON
    if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(&resp.body) {
        match format {
            OutputFormat::Json { .. } => println!("{}", serde_json::to_string_pretty(&json_val)?),
            OutputFormat::Toon { ref fields } => {
                plue::output::print_toon(&json_val, fields.as_deref());
            }
            OutputFormat::Table => println!("{}", serde_json::to_string_pretty(&json_val)?),
        }
    } else {
        // Raw body -- print as-is
        print!("{}", resp.body);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_fields_retain_json_types_and_plain_text() {
        let fields = [
            "enabled=false",
            "count=42",
            "name=a=b",
            r#"code="42""#,
            "tags=[1,2]",
            "empty=",
        ];
        let body = request_body(&fields.map(String::from)).unwrap();
        assert_eq!(
            body,
            Some(serde_json::json!({
                "enabled": false, "count": 42, "name": "a=b", "code": "42", "tags": [1, 2], "empty": ""
            }))
        );
        assert_eq!(request_body(&[]).unwrap(), None);
    }

    #[test]
    fn rejects_invalid_method() {
        let args = ApiArgs {
            method: "FOOBAR".to_string(),
            endpoint: "/repos/test".to_string(),
            fields: vec![],
            headers: vec![],
        };
        let err = run(args, OutputFormat::Table).expect_err("should fail");
        assert!(err.to_string().contains("invalid HTTP method"));
    }

    #[test]
    fn rejects_endpoint_not_starting_with_slash() {
        let args = ApiArgs {
            method: "GET".to_string(),
            endpoint: "repos/test".to_string(),
            fields: vec![],
            headers: vec![],
        };
        let err = run(args, OutputFormat::Table).expect_err("should fail");
        assert!(err.to_string().contains("endpoint must begin with '/'"));
    }

    #[test]
    fn rejects_malformed_field() {
        let args = ApiArgs {
            method: "POST".to_string(),
            endpoint: "/repos".to_string(),
            fields: vec!["bad-field-without-equals".to_string()],
            headers: vec![],
        };
        let err = run(args, OutputFormat::Table).expect_err("should fail");
        assert!(err.to_string().contains("key=value"));
    }

    #[test]
    fn rejects_malformed_header() {
        let args = ApiArgs {
            method: "GET".to_string(),
            endpoint: "/repos".to_string(),
            fields: vec![],
            headers: vec!["bad-header-without-colon".to_string()],
        };
        let err = run(args, OutputFormat::Table).expect_err("should fail");
        assert!(err.to_string().contains("key:value"));
    }
}

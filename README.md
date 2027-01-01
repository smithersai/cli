# Plue CLI

Plue is a command-line client for the Plue API and jj workspaces. Run
`plue --help` for the available commands or `plue repo --help` for repository
operations. A local build uses `cargo build --bin plue`.

Run `plue auth login` in a terminal for browser sign-in. With redirected
standard input, pass `--with-token` to read a token from stdin. Without
that flag the command exits before opening a browser.

## Review and land a specific revision

Run `plue land view 42 -R alice/demo` to see each change's current commit
and the commit each review covers. Add `--json` for `changes[].commit_id`
and `reviews[].commit_id`. Older servers may omit a commit ID. The text
view then shows `unknown`. If a page fails, IDs repeat, or the reported
total changes while reading, the command exits with an error and prints
no partial view. Run it again to fetch the history from the start.

When upgrading from v0.1.0, update scripts to pass `--commit-id` for
every review and merge. Save the full commit ID of the revision you
inspected. Use that same ID for the actions you intend to take.

```sh
plue land review 42 -R alice/demo --approve --commit-id "$reviewed_commit"
plue land merge 42 -R alice/demo --commit-id "$reviewed_commit"
```

If the head moves, inspect the new revision before choosing a new ID.
If the server does not confirm the reviewed commit, check `land view`
before submitting another review. A queued merge still needs to finish.

## Error reporting

Remote error reports are **off by default**. To opt in for one invocation, set
`PLUE_TELEMETRY=1` on that command. Remove the variable to turn reporting off.
Other values keep reporting disabled. A set `DO_NOT_TRACK` variable takes
precedence, even when its value is empty.

Only a command that returns an error after argument parsing can send a report.
Help, usage errors and successful commands send none. A completed raw
`plue api` request can return an HTTP error response as ordinary command
output. Such responses do not count as CLI failures.

The client posts to `telemetry/errors` under the configured `api_url`. It
accepts HTTPS and local HTTP loopback destinations. A URL containing credentials,
a query or a fragment disables delivery. The client uses a separate HTTP client
without the Plue token, custom headers or redirect following. Reporting has a
two-second timeout. A failed delivery preserves the original output and exit
status.

A report has this shape.

```json
{
  "client": "cli",
  "version": "0.1.0",
  "error": { "message": "Command failed", "type": "api_rate_limit" },
  "context": { "command": "repo", "os": "macos", "arch": "aarch64" }
}
```

The command is a recognized top-level name. Arguments, URLs, file paths,
server responses and exception text stay out of the payload. Local stderr can
still contain private information. Review it before sharing. The receiving
service can observe connection metadata including the source IP.

Group reports by command and error type. Counts reflect opted-in clients and
successful deliveries. They have no denominator for an overall failure rate.

| Type | Meaning |
| --- | --- |
| `api_access`, `api_not_found`, `api_rate_limit` | Typed API failures with status 401 or 403, 404, or 429 |
| `api_client`, `api_server`, `api_other` | Other typed 4xx, 5xx or unexpected API failures |
| `timeout`, `body`, `decode`, `transport` | Request deadline, interrupted body, response decoding or another request failure |
| `io`, `command` | Local I/O or a failure without a narrower type |

## Verification

Run `cargo test --lib --bin plue --test cli_api --test cli_telemetry`.
The reporting tests start loopback servers and use a temporary home and a
file-backed test credential store. They check the full JSON body, header
isolation, opt-in behavior, local diagnostics, a rejected report and a
redirect. Use `--offline` when the dependencies are already cached.

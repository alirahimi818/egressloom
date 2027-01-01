# Client settings and self-tests

Native demo versions: Claude Code 2.1.190, Codex 0.180.0 and OpenCode 1.19.6. These are isolated CLI runs against a synthetic loopback provider, not live accounts.

## Installed CLI
The POSIX preview is available via make install under target/dev/bin.
Add that directory to PATH or use the absolute executable path. The following
commands run without Cargo, Python, an account or a provider API key. The selected
client must be installed separately, including any interpreter it requires.
Use a trusted absolute PATH and an isolated test host.

    egressloom self-test
    egressloom doctor codex
    egressloom self-test codex
    egressloom self-test opencode
    egressloom self-test claude

The first command tests the offline engine. The client form launches just one
version-checked CLI with a fixed prompt and temporary profile. It uses loopback
HTTP on the client leg and an [in-memory reply](../src/runtime/route/self_test.rs)
instead of an upstream connection. This checks masking and restoration through
the actual client, **not** provider transport. Success explicitly reports
`provider_tested: false` and `protected: false`. It never falls back from a
failed TLS run to this mode. A separate terminal or IDE session is not covered.

Run `egressloom doctor --check-settings` to see the effective source and enabled
clients without starting them. Validate an export separately with
`egressloom doctor --check-settings routes.json`. To persist it, put a regular
file at the per-user location:

- macOS: `~/Library/Application Support/EgressLoom/routes.json`
- Linux: `$XDG_CONFIG_HOME/egressloom/routes.json` or `~/.config/egressloom/routes.json`
- Windows: `%APPDATA%\EgressLoom\routes.json` (validation only, no client launcher)

An explicit `EGRESSLOOM_SETTINGS` path wins over the user file. A missing
override, invalid file or file symlink stops the check and launch. The built-in
demo defaults apply only when no override or user file is present. The launcher
never searches the current project for settings or edits the selected file.
Package replacement and removal leave user preferences alone.

## Client, provider and model settings

Open [Client settings](../panel/index.html#clients) and export the local draft to
`routes.json` in the checkout. The browser does not change a running process.
The [versioned route parser](../src/settings/mod.rs) and panel use the same
[client catalog](../packs/clients/catalog.js). Provider IDs describe the protocol
family, not a live account. Only the synthetic in-memory reply and loopback witness are implemented.

    make doctor SETTINGS=routes.json
    make self-test CLIENT=claude SETTINGS=routes.json

Schema 1 accepts a nonempty routes object keyed by client ID. Each entry must
have a boolean enabled flag, its exact catalog provider and model, and an integer
timeout_seconds from 5 to 45. Unknown fields, duplicate keys, credentials, URLs
and unsupported combinations reject the entire document. Omitted or disabled
routes in a supplied file cannot start. Without a file, explicit demos use the
available fixtures with a 30-second client timeout. The control is not enforced
on other programs. A version check is independent of route selection.

GitHub Copilot and JetBrains AI Assistant are reserved, not implemented.
Adding a client requires a pinned executable and launch profile, protocol
validation, independent receiver and cleanup tests. A future live provider
configuration must keep its endpoint allowlist, model choices and credential
references separate from executable discovery. Do not put keys in this file.

## Claude Code scope

The bare print-mode fixture disables tools, skills, persisted sessions and
nonessential traffic. It uses a fresh child-only bearer and a test model. The
[Messages adapter](../src/adapters/claude/) accepts one pinned text turn,
removes validated client identity, date and billing scaffolding, and rejects
unknown fields. The independent receiver requires a masked email and plate
and returns one text block with split tokens. Truncated, tool or extra blocks
fail before release. This is not support for arbitrary Claude conversations,
remote accounts, files, shell access, prompt caching or reasoning streams.

## Explicit version check

On macOS or Linux, use `make doctor CLIENT=claude`, `make doctor CLIENT=codex` or `make doctor CLIENT=opencode`
only with trusted executables and interpreters on PATH. The Rust doctor command checks absolute PATH entries, launches only the selected
client with `--version` in a disposable home and does not forward account
variables. It reports a JSON version match (exit 0) or failure (1); invalid
arguments return 2. Unknown output is never echoed. The five-second timeout
stops the probe process group. Cancelled or timed-out demos also stop their
process group. Descendants that create a separate session can escape this group. This is not a network sandbox.
A version match always reports `protected: false`; it does not start a route.

## Interrupted replies

The supervised loopback route buffers the response before releasing it. A TLS
failure, redirect, provider error, unsupported or conflicting media type, tool
request in a text-only reply, early disconnect or missing completion event
ends the run with `upstream-failed`. The client gets
no partial display from that exchange. The launcher stops the session rather
than forwarding client retries: the destination may already have processed
the masked request. A fresh run uses a new profile and credentials.

This does not undo a completed delivery or cover traffic outside the launcher.
The in-memory self-test does not exercise TLS or network failure handling.

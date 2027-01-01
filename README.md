<picture>
  <source media="(max-width: 640px)" srcset="brand/mobile.svg">
  <img src="brand/header.svg" width="100%" alt="EgressLoom — Mask sensitive data in AI requests">
</picture>

EgressLoom is a local Rust engine for inspecting structured AI requests.
It replaces matching values with opaque tokens and can block a request
when a policy requires denial or approval.

**Developer preview.** Use synthetic data only. EgressLoom does not intercept
system traffic, protect live accounts or guarantee that every sensitive value
will be detected.

[Quick start](#quick-start) · [Installers](#installers) · [Client settings](docs/client-lifecycle.md) · [Detector packs](docs/packs.md) · [Contributing](CONTRIBUTING.md)

## Quick start

From a checkout with Rust, Cargo, a native build toolchain and Make:

```sh
make self-test
make inspect INPUT=examples/offline/request.json
```

The [sample request](examples/offline/request.json) contains an email address
and a German license plate:

```json
{"input":"Contact qa@example.invalid about B-AB 1234."}
```

The CLI writes a single JSON document to stdout. Tokens are fresh on each
run and shortened here for readability:

```json
{"input":"Contact [EL_5d29987f…] about [EL_a11a777e…]."}
```

No provider account, network request or model is needed for inspection.
The offline CLI accepts a subset of Chat and Responses JSON, with a 64 KiB
limit on both input and output. Images, files and arbitrary tools are not
supported. See [policy examples, exit codes and known misses](docs/offline.md).

## What gets inspected?

- **Text in supported fields.** Rules look for email addresses, labelled names
  and addresses, Git attribution, credential assignments, German plates,
  payment card numbers, EU IBANs and VINs. A match is not proof of validity.
- **Git content included in a prompt.** The engine can mask matching text from
  a commit or diff. It does not crawl your repository or rewrite its history.
  See [Git coverage](docs/coverage/git-history.md).
- **Policy decisions.** Denial takes precedence over approval, masking and
  explicit allowance, in that order. Approval blocks output in this preview.
  An explicit allow rule can expose the original value.

## Try a client locally

Run `make panel`, then open [the panel](panel/index.html) from your local
checkout. Review synthetic cases, enable or disable demo clients, adjust
timeouts and export settings. Exporting a draft does not change traffic.

On macOS or Linux, try an isolated client check with a
[supported client version](docs/client-lifecycle.md) installed separately:

```sh
make install
target/dev/bin/egressloom doctor --check-settings
target/dev/bin/egressloom self-test claude
```

Use `codex` or `opencode` instead of `claude` for the other supported demos.
Each check runs one client with a temporary profile and a synthetic loopback
provider. A passing result verifies that exchange, not a live provider connection.

## Installers

### Homebrew on macOS

Build the beta locally from pinned source instead of downloading the
unnotarized DMG. Homebrew installs Rust as a build dependency.

```bash
brew tap alirahimi818/egressloom https://github.com/alirahimi818/egressloom.git
brew trust --formula alirahimi818/egressloom/egressloom
brew install alirahimi818/egressloom/egressloom
egressloom self-test
open "$(brew --prefix egressloom)/libexec/EgressLoom.app"
```

The app lives in Homebrew, not Applications. You can drag it to the Dock.
See [Homebrew installation](packaging/README.md#homebrew) for upgrades and removal.

### Direct downloads

[Beta 2 downloads and checksums](https://github.com/alirahimi818/egressloom/releases/tag/v0.1.0-beta.2)
include a local panel and CLI. The panel opens in your browser. The packages
are not publisher-signed or notarized. Do not bypass OS security warnings.

- **macOS:** open the [universal DMG](https://github.com/alirahimi818/egressloom/releases/download/v0.1.0-beta.2/egressloom-0.1.0-beta.2-universal.dmg) and drag EgressLoom to Applications.
- **Windows x64:** run [Setup](https://github.com/alirahimi818/egressloom/releases/download/v0.1.0-beta.2/egressloom-0.1.0-beta.2-windows-x64-setup.exe), then open EgressLoom from Start.
- **Linux x86_64:** use APT or DNF on a recent distribution. Review the
  [installer](packaging/linux/install.sh) before running the release script:

```bash
curl -fsSL https://github.com/alirahimi818/egressloom/releases/download/v0.1.0-beta.2/install.sh | bash
```

See the [package guide](packaging/README.md) for manual installation, local
builds, CLI paths and removal.

## Development

Run `make check` for the branch checks or `make help` for available commands.
Python is used by the test suite, not by the installed Rust engine.
See [contributing](CONTRIBUTING.md) and [generated scenarios](docs/coverage/scenarios.md).

Released under the [MIT license](LICENSE).

# EgressLoom offline preview · S1

Synthetic inputs only. This unsigned local transformation tool never routes traffic. Use the build matching your OS and architecture. From the unpacked directory:

    ./egressloom-offline --version
    ./egressloom-offline packs
    ./egressloom-offline self-test
    ./egressloom-offline inspect < request.json
    ./egressloom-offline inspect --policy approval.json < request.json
    ./egressloom-offline inspect --policy deny.json < request.json

Self-test checks masking, bytewise trusted display and rejection. Inspect emits one JSON document with fresh opaque tokens. The last two examples intentionally return 4 and 3 with empty stdout. No installation, model, account, Python, Rust toolchain or server is needed to run the binary.

## Policy and limits

Use a nonempty JSON object. The offline modules are base-email, de-plate, finance-card, finance-iban, finance-iban-eu and automotive-vin. The packs command lists these and lab-only entries separately via the offline flag. Omitted modules still mask. Decisions in descending priority: deny, ask, mask, allow. Ask blocks because there is no approval UI. Explicit allow can expose originals. Unknown keys, duplicate keys and invalid options fail closed. Exit codes: 0 success, 1 output error, 2 configuration/usage, 3 policy denial, 4 pending approval, 5 inspection error or limit.

One UTF-8 JSON request per invocation, 64 KiB maximum input and serialized output. Only the lab subset of Chat and Responses fields is accepted. No arbitrary tools, images, files or complete provider protocol. German IBAN candidates require DE (case insensitive) followed by 20 ASCII digits. The separate finance-iban-eu rule covers the other 26 EU country codes by their national letter/digit shapes. A German policy override does not change this rule. Standard four-character group boundaries accept a single Unicode space separator, tab or hyphen. Masking is independent of checksum validity; missing digits, extra digits and non-EU formats are outside these rules. Card candidates require 13–19 ASCII digits, compact or in selected space/hyphen groupings, and a nonzero Luhn sum divisible by ten. Mistyped numbers can pass through. VIN candidates require 17 characters with at least one letter and four final digits; this is a shape check only and can match unrelated IDs. The rules have known misses including partial international emails and lowercase plates. Do not rely on this preview for personal data.

## Restoration boundary

The Rust library returns a new in-memory vault with each successful document. Keep it with that request only. Feed each trusted, non-executable display its own stream; never use this API for commands, tool arguments, URLs or untrusted consumers. Drop streams and the vault on completion, cancellation or error. Stored mapping values are zeroized on drop, not every copy of input or display text. No durable storage or cross-process recovery. The CLI discards the vault immediately; self-test exercises restoration internally.

Limits: 1,024 mappings, 64 KiB of original values per vault, 1 MiB input and output per stream. Unknown tokens stay literal. Identity binding, expiry timers and provider event sequencing belong to future runtime work.

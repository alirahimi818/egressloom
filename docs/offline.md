# EgressLoom offline preview · S1

Synthetic inputs only. This unsigned local transformation tool never routes traffic. Use the build matching your OS and architecture. From the unpacked directory:

    ./egressloom-offline --version
    ./egressloom-offline packs
    ./egressloom-offline self-test
    ./egressloom-offline inspect < request.json
    ./egressloom-offline inspect --policy approval.json < request.json
    ./egressloom-offline inspect --policy deny.json < request.json

Self-test checks masking, bytewise trusted display and rejection. Inspect emits one JSON document with fresh opaque tokens. The last two examples intentionally return 4 and 3 with empty stdout. No installation, model, account, Python, Rust toolchain or server is needed to run the binary.

## Optional user install (macOS and Linux bundles containing install.sh)

From a trusted unpacked archive, as your normal user:

    sh install.sh install
    "$HOME/.local/bin/egressloom-offline" self-test
    sh install.sh uninstall

Keep the extracted installer for removal. No PATH, login profile, service or
proxy changes are made. The installer needs a real home directory, hard links
and sha256sum or shasum. It checks a staged copy before installing. It refuses
collisions and will not uninstall a changed executable or an unmatched receipt.
To update, run `sh install.sh replace` from the new trusted bundle. To roll
back, repeat with the previous trusted bundle. Keep both archives. Replacement
checks ownership, swaps the executable without an uninstall gap and restores
the previous binary and receipt if the installed self-test fails. The two
files are not a single crash-atomic transaction. The hidden receipt is a
local change check, not a publisher signature. A hard interruption can leave a
lock under ~/.local/bin; inspect the lock, receipt and binary before manual
recovery. Never run this script with sudo. Windows uses the portable CLI only.

## Policy and limits

Use a nonempty JSON object. The offline modules are base-email, base-git-identity, base-secret-assignment, base-person-label, base-address-label, de-plate, finance-card, finance-iban, finance-iban-eu and automotive-vin. The packs command lists these and lab-only entries separately via the offline flag. Omitted modules still mask. Decisions in descending priority: deny, ask, mask, allow. Ask blocks because there is no approval UI. Explicit allow can expose originals. Unknown keys, duplicate keys and invalid options fail closed. Exit codes: 0 success, 1 output error, 2 configuration/usage, 3 policy denial, 4 pending approval, 5 inspection error or limit.

One UTF-8 JSON request per invocation, 64 KiB maximum input and serialized output. Only the lab subset of Chat and Responses fields is accepted. No arbitrary tools, images, files or complete provider protocol. German IBAN candidates require DE (case insensitive) followed by 20 ASCII digits. The separate finance-iban-eu rule covers the other 26 EU country codes by their national letter/digit shapes. A German policy override does not change this rule. Standard four-character group boundaries accept a single Unicode space separator, tab or hyphen. Masking is independent of checksum validity; missing digits, extra digits and non-EU formats are outside these rules. Card candidates require 13–19 ASCII digits, compact or in selected space/hyphen groupings, and a nonzero Luhn sum divisible by ten. Mistyped numbers can pass through. VIN candidates require 17 characters with at least one letter and four final digits; this is a shape check only and can match unrelated IDs. Git attribution and credential assignment patterns mask matched text, not entire repositories. Multiline secrets, encoded data and unlabelled values can pass. Email candidates include Unicode letters, combining marks, internal apostrophes and punycode suffixes. This is not mailbox validation: quoted local parts, obfuscated addresses and emoji can be missed or only partly masked. German plate candidates use uppercase by default. Mixed case is also recognized after explicit fields such as `Kennzeichen:` or `plate=`. Unlabelled lowercase plates can pass through, and uppercase release IDs can resemble plates. Do not rely on this preview for personal data.

### Protected terms: exact values from a trusted local policy

For known identifiers, names or project codes, add a nonempty list of distinct
strings to the existing policy. Keep this file private, outside source control.
Use synthetic values in this preview. For example:

```json
{"protected-terms":["sample-project-41","Mira Example","example-ref-92"]}
```

Pass the file to `inspect --policy FILE` or `inspect-record --schema SCHEMA --policy FILE`.
The engine compiles the list once per engine. It matches literal UTF-8 substrings
including overlapping terms and matches across adjacent parts of a logical text.
No regular expressions, case folding, Unicode normalization or decoding of
arbitrary encodings are applied. Register variants explicitly. Separate fields
and messages are not joined. Empty, whitespace-only and duplicate terms are
configuration errors. The complete policy must fit in 64 KiB.

A term is masked even if a pack allows it, a release ID is approved, or a
model finds nothing. A stricter rule can still stop the entire request. Matches
in structural identifiers block release. After masking, the engine rechecks
logical text, decoded output strings and keys, and the serialized JSON. A match
left over or newly formed (including in a token or a protocol constant) blocks
the entire document. Avoid short, common terms that collide with ordinary text
or JSON syntax. More than 65,536 term matches in one logical text fail closed.

This check covers the offline engine's output, not traffic outside the engine,
later transformations, unregistered variants or trusted local restoration.

## Restoration boundary

The Rust library returns a new in-memory vault with each successful document. Keep it with that request only. Feed each trusted, non-executable display its own stream; never use this API for commands, tool arguments, URLs or untrusted consumers. Drop streams and the vault on completion, cancellation or error. Stored mapping values are zeroized on drop, not every copy of input or display text. No durable storage or cross-process recovery. The CLI discards the vault immediately; self-test exercises restoration internally.

Limits: 1,024 mappings, 64 KiB of original values per vault, 1 MiB input and output per stream. Unknown tokens stay literal. Identity binding, expiry timers and provider event sequencing belong to future runtime work.

## Trusted records

Use a schema chosen by the operator, never supplied by the incoming document. The schema is a small EgressLoom field map, not the JSON Schema standard. Its root must be a nonempty object. Example:

    ./egressloom-offline inspect-record --schema record-schema.json < record.json
    ./egressloom-offline inspect-record --schema record-schema.json --policy deny.json < record.json

The bundled example masks the entire family name, street and city regardless of language. Only detected spans in the note are masked. The second command denies the complete document because the note contains an email.

- Objects require exactly the declared keys. A single-element schema array describes every item of a list. Empty input lists are accepted. Unexpected keys, missing fields, duplicate keys, type mismatches and non-string leaves reject the document.
- Use 'mask' for an entire nonempty value, 'scan' for normal detectors, 'ask' to require approval or 'deny' to block. There is no general field-level bypass. Pack-level denial and approval still apply under a whole-field mask. No partial record is returned.
- Field names are preserved, not inspected: use fixed non-sensitive keys. Each string is a separate logical value; scan does not join fragments across fields. This is not name recognition in free text or automatic discovery of address fields. Ordinary inspect still accepts only its original protocol subset.

### Release identifiers that resemble German plates

A trusted schema can list exact, already-public identifiers for one release
field. Never derive this list from a prompt, repository content or model output.
For example:

```json
{"build":["release-id",["QA-X 73","CI-R 42"]],"note":"scan"}
```

With the default policy, `QA-X 73` stays visible in `build` but is masked in
`note`. The exception applies only to a single whole-value German plate mask.
It cannot override denial, approval, other packs or required detectors.
Unlisted nonempty values are masked in full. An actual plate equal to a listed
ID is indistinguishable in that field: use this only for trusted build metadata.
For mixed-purpose fields use `scan` or `mask`. Free text has no exception.

Lists contain 1–256 distinct, case-sensitive values of 1–32 ASCII uppercase
letters, digits, internal spaces or hyphens. No patterns or wildcards. Approved
values skip incremental reuse so this decision cannot cross field boundaries.

## Labelled text and limited prose cues

In ordinary inspect mode or a scan field, an explicit form label can mask a value even when there is no structured record. For example, `Full name: Alex Example | Anschrift: Testweg 8` retains both labels and the pipe but replaces each value with a separate token. Labels can mix languages. The two packs are independently configurable.

Labels match at line starts or after a semicolon or pipe. The name pack also recognizes limited English and German cues such as "Please contact", "Callback for", "Rückruf für" or "Mein Name ist" followed by at least two capitalized name words. Titles stay outside the mask; middle initials and particles such as "van der" or "de la" can join the words. After a bare contact, review or approval cue, a narrow set of exact department phrases such as “Technical Support” and “Help Desk” is ignored. This exception does not apply to explicit name fields, titles or self-identification. Other team names can still match, and a person whose name coincides with a department can be missed in prose.

In requests like `Could Alex Example review this?` or `Dafür ist Anna Beispiel zuständig`, the name must also precede a recognized action. Selected email closings such as `Best regards` and `Viele Grüße` can precede a name after a comma or on the next line. Department exceptions (including `Quality Assurance` and `Interne Revision`) do not override signatures or explicit name fields. The detector also checks names in introductions (`Ich bin Anna Beispiel`), between commas after selected roles (`our manager, Alex Example,`), and at the start of a clause before certain verbs (`Alex Example replied`, `Anna Beispiel ruft morgen an`). It does not treat every pair of capitalized words as a person. Bare names, unfamiliar verbs and unusual capitalization can still pass through. Organization names may look like people, and filters for common team names can miss real people.

Review and introduction phrases such as `Reviewed by Alex Example` and `Unsere Kollegin heißt Anna Beispiel` use the same name rules. A street without a locality or unit still needs a cue such as `Deliver to` or `Treffpunkt ist`. Without a cue, the detector looks for a house number, street and comma-separated locality. Number-first forms such as `12 Sample Road, Test Bay` and distinctive compounds such as `Beispielweg 8, Neustadt` can match without a postcode. More ambiguous number-last forms such as `Am Markt 8, 12345 Neustadt` require one. Selected locality prefixes such as `St.` are included. For number-first addresses, a unit such as `Apt 5` after the comma can also substitute for a locality. A time alone after `Meet at` does not qualify. Only selected street endings and capitalized words are recognized. Selected abbreviations such as `Rd.` and `Str.` and locality connectors such as `am` and `an der` are supported. A final period after `Rd` stays outside the mask unless followed by a comma and locality. Other abbreviations and lowercase locality words can leave part of an address visible; a capitalized instruction after a comma can be mistaken for a locality.

Delivery and office location cues can also introduce addresses, including street names like `Am alten Markt 2` and `An der Mühle 9`. A cued street address can include a comma-separated unit before the city, as in `Ship to 27 Meadow Rd., Apt 12B, East Bay, CA 90001`. A labelled or cued street address can include up to three consecutive unit or postcode/locality lines. Recognized shapes include numeric, Polish, Portuguese, Dutch, spaced three-plus-two digit codes and selected UK codes after the city. A continuation like `Sample Bay, NY 10001` or the same shape with a ZIP+4 suffix is also included. These are shape checks, not postal validation. Other values stop at the next separator or line break. Unmarked names and unrecognized continuation lines can still remain visible. Conversely, trailing prose within the same field can be masked. For known layouts use a trusted schema rather than relying on these heuristics.

## Optional local name evidence (Rust only)

`Engine::with_person_model` accepts a trusted in-process `Detector`. The caller supplies inference; the CLI does not ship, download or run a model. The provider sees original text and must stay local. Return complete UTF-8 byte ranges for leading name words or full names (without titles), not raw subword indices. A provider can propose either a given name or a surname as the first word; it must not forward unrelated entity classes. Report all bytes inspected or return an error on truncation or inference failure.

The engine checks these candidates against the full-name grammar. A full name can specify where the surname ends; when both ranges start together it takes precedence over expansion from the first word. Single words, partial words and department-like candidates may be skipped. This is supplementary evidence, not a way to enforce masking of every model output. Use `with_required_detector` for unconditional masking of every supplied span.

Accepted names inherit `ask` and `deny` from `base-person-label`; otherwise they are masked even on `allow`. Existing rule hits are never removed. Invalid byte ranges or incomplete coverage block release. Inference runs on each logical text, even for cached record fields.

## Incremental record inspection (Rust only)

For repeated edits to one trusted record, call `engine.record_session(&schema)?`
once, then `session.process(&wire)?` for each complete revision. Use a separate
session per document and user. Drop it on close or call `session.clear()` to
discard findings immediately. The CLI and ordinary `process_record` do not
retain this state. Chat requests and streaming output never use it.

The session borrows a fixed engine and schema. It validates the whole document
on every edit, rescans changed fields in full, reruns required detectors and
issues tokens from a new vault every time. Only built-in mask offsets from the
last successful revision can be reused. Cache keys are session-salted SHA-256
digests of complete decoded fields. No input strings, tokens or vaults are
stored in the cache. Treat fingerprints and offsets as sensitive metadata.

At most 128 distinct fields of at least 64 bytes and at most 64 mask ranges
per field are retained per revision. Other fields take the full scan path.
An error clears the session cache. After 60 seconds idle, entries are discarded
on the next call, not by a background timer. `reused_fields()` reports hits
for the last successful call and resets to zero on error or clear.

# Coverage inventory and generated scenarios

[Entity register](entities.json) · [Rule contract](../packs.md)

## Tracking missing coverage

The register lists targets, **not detections**. Its initial 22 families and 207 stable entity IDs are a starting inventory, not an exhaustive legal taxonomy. Each entity has one canonical home. Cross-reference the entity field in the offline CLI's `packs` output: no matching pack means unimplemented, offline=false means lab only, offline=true means a limited offline rule. None implies complete coverage of a family, country or traffic route. Multiple country and industry variants may share an entity. Do not equate a postal code with an address or a pattern match with a verified identity.

For every new data source or missed example:

1. Map it to an entity or add a new stable ID. Keep old IDs for regression history. Record languages, writing systems, country variants, industries and tenant-specific labels separately. Include mixed jurisdictions and unknown locale.
2. Identify surfaces: prompts, structured fields, code, diffs, logs, tool calls/results, documents, attachments, images and metadata. Record whether each should be inspected, denied or reviewed. Include combinations that reveal identity only together.
3. Add a synthetic positive generator, confusing negatives, malformed and borderline inputs, a fixed regression and independent holdout. Never use real production payloads. Register new detectors as lab-only first. Catalog tests reject undocumented entities and the generated suite rejects missing sample generators.
4. Track exact boundaries, missed values, false positives, blocked unsupported formats and uninspected routes separately. Review gaps at each release. Do not count denial as recognition or generated volume as real-world accuracy.

## Running and replaying

From the repository root, no live provider, credentials or external model required:

    cargo test --locked --release --test generated -- --nocapture
    EL_ROUNDS=50 cargo test --locked --release --test generated -- --nocapture
    EL_SEED=48594d2eb351e9cb EL_ROUNDS=50 cargo test --locked --release --test generated -- --nocapture
    EL_CASE=v1:48594d2eb351e9cb:0:chat:8192 cargo test --locked --release --test generated generated_matrix -- --nocapture

[Runner](../../tests/generated.rs) · [Prompt composer](../../tests/generated/prompt.rs) · [Entity factories](../../tests/generated/entities.rs) · [Seeded choices](../../tests/generated/random.rs)

The default test suite draws a fresh seed from the OS and runs two rounds. EL_ROUNDS accepts 1–1000. Save the source revision, generator version, seed and case ID with a failure. EL_CASE takes precedence and rejects unknown IDs. IDs are version:hex-seed:round:scenario:size or version:hex-seed:round:pack:pack-id. Keep the same seed, round and size to compare the same sensitive text across scenarios. The clean control generates only background. The size is a background target, not a wire length. Request logs include actual serialized bytes, stream chunk width and SHA-256, not raw content. Replay reproduces the synthetic request, not random vault tokens. Bump the generator version when changing generation semantics. Preserve minimized failures as fixed cases.

Each round runs four background sizes (128, 1024, 8192 and 40000 bytes plus jitter) across eight scenarios, then one independent span check per registered pack. Background fragments mix English and German prose, UTF-8, SQL, JSON, code, patches and Markdown. Insertions vary order, position, separators, values and repetitions. The expected masked text is constructed during insertion, not inferred from detector matches.

- Input, split chat and tool output: require exact masking, unchanged surroundings and byte-exact trusted restoration across varying chunk boundaries.
- Clean control: require unchanged text. Deny and ask: require the specific policy result, not a generic error.
- Image: attach a generated inline SVG with a separate synthetic email. Require unsupported rejection below the size cap. This tests the boundary, not OCR.
- Oversize: exceed 64 KiB and require rejection. Pack checks include lab-only rules without activating them.

## Next scenario families

Expand beyond the current grammar with independent authors and unseen templates. Add conversations spanning turns, nested tools, escaped or fragmented values, misspellings, multilingual names and street addresses, repeated secrets across files, mixed clean and sensitive documents, and exact byte-limit boundaries. Add raster receipts, screenshots, rotated or blurred scans, handwriting, PDF text and image layers, spreadsheets, archives, audio transcripts and hidden metadata. For OCR, store synthetic bounding boxes and expected text separately and verify both recognition and redaction. Reuse IDs in transport trials with destination-side evidence, cancellation, retries and policy changes. Keep customer discovery and independent accuracy evaluation separate from this regression suite.

## V3 multilingual profiles and V2 replay

The generated suite retains the V1 matrix above. Each round also shuffles [language templates](../../tests/generated/profiles/languages.json) independently of [country contexts](../../tests/generated/profiles/countries.json). Each of the 27 profiles runs as plain input and one other scenario, adding 54 checks per round. Every round covers all 24 primary languages and 27 country contexts, but not every combination. Half the profiles mix two languages. Current domains: finance, automotive, health and insurance. Each profile includes localized labels, randomized sentences and structured snippets. The country selects a code and city, **not** country-specific identifiers, legal requirements or a detector policy. V3 adds a synthetic German IBAN to each non-clean profile, including mixed-country text. Finance profiles put it first so chat splits may fall next to Unicode separators. V2 IDs still reproduce the original four-entity grammar. These short synthetic templates are not native-speaker validation or an independent accuracy sample.

Choose a combination directly, including ones not drawn in the random matrix:

    EL_CASE=v3:00000000000000ab:0:pl+de:DE:insurance:1024:chat cargo test --locked --release --test generated generated_matrix -- --nocapture

ID fields are version, hexadecimal seed, round, primary+secondary language (repeat for monolingual), country, domain, target bytes and route. Change just the route to compare the same sensitive text. The clean control omits injected values. Use 128, 1024, 8192 or 40000 for size. Routes are input, chat, tool, clean, image, oversize, ask and deny.

Add a language with two or more text variants and labels for each domain; add country contexts separately. For new domains extend the domain list, localized labels and focus mapping in the [composer](../../tests/generated/profiles/mod.rs). Keep old grammar versions for replay. Future work: native review, inflected phrases, domain-specific document layouts and independent country-format holdouts.

## Exact UTF-8 boundaries

Run `cargo test --locked --release --test boundaries`. The [boundary suite](../../tests/boundaries.rs) separately tests clean input and masked output at 65,535, 65,536 and 65,537 serialized bytes for each language. It includes escaped quotes, backslashes, newlines and emoji. A too-large request must be unsupported; a valid request whose masked output grows beyond the cap must return a limit error without releasing a document. These fixed cases complement random sizes and do not count toward generated matrix totals.

## Context regression cases

Run `cargo test --locked --test context` to exercise the [context suite](../../tests/context.rs).
For each English and German cue set, seeds 0–199 generate a name, a labelled
multiline address and one negative control per entity. Failures identify the
language and seed. The checks compare exact UTF-8 byte ranges, not just the
number of detections. Separate cases check field delimiters, policy decisions,
split requests and bytewise restoration.

These are developer regression cases, not independent holdouts. Templates
repeat across seeds and a postal format does not establish a person's country.
The panel reports its own small pack fixtures, not the generated test count.

## Full inspection timing

Run `make bench` on an idle host. The release workload compares strict JSON
decode and serialization against the same operations with all default offline
rules, policy and token creation. Each input is measured 100 times after five
warmups per path. The reported p50 and p95 use nearest ranks in microseconds.
Engine initialization is timed separately. The inputs are exactly 4 KiB and
32 KiB of serialized UTF-8; these are byte counts, not model token counts.
The benchmark checks the output before timing. It excludes process startup,
client transport, display restoration and model inference. Do not compare
results from different machines or treat them as a live latency guarantee.

The same benchmark also compares full and incremental inspection of 64 record
fields with one edit per revision. Both paths receive identical revisions,
serialize the result, and discard each vault. This is a field reuse measurement,
not an incremental chat or token-stream benchmark. The [equivalence tests](../../tests/incremental.rs)
compare masked output after normalizing fresh tokens and verify restoration.

The [revision matrix](../../tests/incremental/revisions.rs) exercises 24 edits
per language profile, including reordering, duplication, deletion, changes
around the 64-byte reuse threshold and conflicting ask/deny decisions.
It uses a fresh seed by default. To replay a failure, copy the hexadecimal
seed from the test output:

    EL_SEED=11 cargo test --locked --test incremental multilingual_edits -- --nocapture

The reference is the full engine with the same rules. Equivalence is not
evidence that those rules detect every sensitive value.

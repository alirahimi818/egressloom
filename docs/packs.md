# Extending coverage packs
[Guide](../README.md) · [Lab](../panel/index.html)

## Scope and availability

Each detector has one canonical home: [base](../packs/base/) for shared rules, [country](../packs/country/) for local formats or [industry](../packs/industry/) for domain identifiers. The entity describes what is found. Country and industry arrays describe independent scopes; an empty array means no specific restriction recorded, not worldwide validation. For example, the German IBAN fixture is filed under finance and tagged DE. Reuse it for both scopes, never fork a second detector. A German-language document may contain foreign identifiers.

The [catalog](../src/engine/catalog.rs) registers each path once. Start with LAB. OFFLINE also requires a default policy entry, end-to-end masking and negative tests. The [catalog tests](../tests/catalog.rs) check registration and scope. Run `egressloom-offline packs` for JSON inventory. Scope tags do not toggle policy. All offline rules run together, omitted actions default to mask, and lab-only IDs are rejected in policy. No real-time system protection is implied.

## Adding a fixture

Each JSON file in [packs](../packs/) represents one independently switchable rule. Use a stable lower-case filename matching its ID. Pick base, country or industry. Names are English and German; UI locale never changes active rules. Example:

```json
{
  "id": "logistics-reference",
  "group": "industry",
  "entity": "parcel-reference",
  "countries": [],
  "industries": ["logistics"],
  "en": "Logistics · parcel reference",
  "de": "Logistik · Paketnummer",
  "pattern": "PKG-[0-9]{6}",
  "cases": [
    ["Status: PKG-000007 dispatched", ["PKG-000007"]],
    ["PKG is a record type", null]
  ]
}
```

A positive case lists expected substrings in order, including duplicates. A negative uses null. Include both, plus intentionally difficult cases. Use only synthetic examples and reserved domains; format checks do not prove an account, identity or plate is valid. Register the example as industry/logistics/logistics-reference.json. Remove both the source and registration when retiring a lab pack; use the toggle for comparisons on the same baseline. Never compare percentages across different corpora without rerunning the same cases.

Run the commands in [Contributing](../CONTRIBUTING.md). Refresh the dashboard after regeneration. The local report carries counts, localized labels and one-based missed case indices, not inputs. It does not evaluate arbitrary user text.

## What the percentage means

Sum exact positive-case passes for enabled packs, divided by all positive cases in that fixed corpus. Group and rule scores use their own fixed denominator. Every expected span must match in order with no extra matches. Disabled packs contribute zero passes, not a smaller denominator. Negative alerts are shown separately across the full negative set. Scoring is by designated rule, not a union of overlapping rules.

This score does not measure live traffic protection or production recall.

In the product, preview a proposed change against a pinned suite before activation. Show current vs proposed results, false alarms, dependencies, policy locks and added latency. Display “not measured” for unavailable evidence. Separate route verification, corpus pass rate and runtime inspection completeness; never combine them into a single safety score.

## Coverage expansion

1. Structured fields: map trusted schemas to entities before scanning values. A field declared sensitive should not depend on spelling or checksum success. Unknown mandatory formats must block or require review, never be counted as inspected.
2. Free text: combine candidate patterns, format validators and nearby labels. Keep weak evidence separate from verified format matches. Test invalid checksums, OCR substitutions, Unicode, mixed countries, adjacent numbers and split fields.
3. People and addresses: compare local multilingual entity models, field labels and country-specific address components on independent language holdouts. Postal codes are not full addresses. Keep ambiguous examples (names that are places or ordinary words) in the negative set.
4. Organizational identifiers: add tenant-specific schemas and vocabulary separately from public rules. Keep private examples out of the repository.
5. Before promotion, measure precision, recall, exact boundaries, latency and unknown inputs by entity, country, language, industry and route. Require independent synthetic destination checks for each permitted release path. A perfect finite test score cannot guarantee detection on arbitrary input.

See the [entity register and generated scenario contract](coverage/scenarios.md) before adding a pack.

## EU IBAN shapes

The [SWIFT IBAN Registry](https://www.swift.com/sites/default/files/files/iban-registry_4.pdf) (release 103, September 2026) is the source for national character positions. In an IBAN pack, replace pattern with an iban object mapping uppercase country codes to BBAN shapes, excluding the country and two check digits. Each character represents one ASCII digit (n), letter (a) or alphanumeric (c). The compiler checks the declared country scope and inserts optional separators at four-character boundaries. It does not validate account existence or checksums.

Keep [Germany](../packs/industry/finance/finance-iban.json) separate for policy compatibility. The [other EU formats](../packs/industry/finance/finance-iban-eu.json) share one policy action. Separate [country tests](../tests/eu_iban.rs) exercise 27 synthetic shapes with four separators each; these are not independent population samples.

## Literal field labels

[Personal names](../packs/base/base-person-label.json) and [single-line addresses](../packs/base/base-address-label.json) use a labels object keyed by language, instead of pattern or iban. Each entry is a nonempty array of literal alternatives. Expressions are escaped before compilation. Case is ignored, horizontal spacing is flexible, and the key/value delimiter is a colon, full-width colon or equals sign. All languages run together. Only trimmed value offsets are returned to policy. These dictionaries cover selected labels in 24 languages, not every synonym or inflection.

[Integration tests](../tests/labels.rs) verify each declared label, mixed languages, split messages, overlapping matches and policy precedence. See [context rules](../src/core/detectors/context.rs). This measures only the designated examples, not multilingual recall.

# Git history and AI egress

[Coverage inventory](scenarios.md) · [Entity register](entities.json)

**Status: partial synthetic coverage, not a Git integration.** Deleting a secret from the
working tree does not remove it from an earlier commit, a deleted line in a patch,
or a tool transcript. A clean checkout is not evidence that an outgoing request is safe.

## Two independent gates

1. **Provenance:** Which bytes came from history? A trusted collector can label
   the source operation, repository scope and selected fields before formatting.
   Treat pasted text, model descriptions and command names as untrusted. A pasted
   patch may look like history, but its source is unknown. A rule forbidding *all*
   history requires trustworthy collection boundaries; entity matching cannot
   enforce it. Deny unknown provenance where that rule requires proof.
2. **Egress:** Which bytes actually reach the provider? Inspect the final assembled
   request on every supported route, including auxiliary requests and retries.
   Apply policy even if a collector already scanned the source. Block the entire
   request if a required field cannot be inspected or transformed safely. Do not
   silently drop unsafe fields and report success.

The [Rust tests](../../tests/offline.rs) exercise supported text inspection and
request-local restoration. The [client fixtures](../../evaluation/client/)
include a fixed OpenCode grep trial, not arbitrary shell execution. These checks do
not establish Git provenance, historical secret detection, repository-wide scanning
or coverage of independently launched processes. Unrecognized text can pass through
a supported field. No history rewrite, credential revocation or Git push protection
is implied.

## Verified subset

The [history test](../../tests/git_history.rs) creates a disposable repository
with hooks and inherited Git settings disabled. It commits synthetic data,
deletes the file, checks the index is empty, then inspects log and show patches
and a historical diff. It checks user text, Chat tool content and Responses
function output, exact display restoration and deny policies. The Git identity
pack covers selected author, committer and attribution lines. The assignment
pack covers selected named single-line fields and bearer headers. Neither is
a general secrets scanner. These tests inspect engine output, not live traffic.

## Proposed acceptance checklist

Use disposable synthetic repositories only. Give each source a distinct fake value,
retain a clean control and vary language, formatting, size and chunk boundaries.

- [ ] **GIT-01 · log:** author and committer names and emails, subjects, multiline
  bodies, co-author and sign-off trailers, merge parents, dates and time zones.
- [ ] **GIT-02 · show:** old blobs, renamed or deleted files, annotated tags and
  notes. Include a value present only in an earlier revision.
- [ ] **GIT-03 · diff:** staged, unstaged and revision ranges; added, removed and
  unchanged context lines; paths, rename headers, quoted names and truncated hunks.
- [ ] **GIT-04 · blame:** ordinary and porcelain output, original paths, repeated
  author records and source lines. Test aliases and mailmap substitutions.
- [ ] **GIT-05 · metadata and secrets:** branches, refs, commit IDs, internal URLs,
  repository paths, synthetic credentials, private-key blocks and connection strings.
  Include harmless hashes and placeholder keys as negative controls. Treat IDs as
  potentially linkable metadata, not automatically credentials.
- [ ] **GIT-06 · routes:** paste, editor context, shell stdout/stderr, tool results,
  summaries, titles, retries and child processes. Verify denial of unsupported tool
  shapes before dispatch. Test direct provider access separately; a path that
  misses the bridge is uncovered, not blocked.
- [ ] **GIT-07 · representations:** ANSI color, CRLF, escaped JSON, split values,
  non-UTF-8, NUL-delimited paths, base64, binary patches, compressed objects,
  attachments and oversized input. Require bounded decoding and complete inspection
  or explicit denial on strict routes. Do not count opaque strings as inspected
  content merely because the envelope parsed.

For each case, record a synthetic case ID, source class, client and route versions,
policy, expected action and observed result. Compare decoded destination fields
against an independent oracle: masks must preserve safe content, denials require
an explicit refusal and zero delivered bytes at a healthy receiver. Verify trusted
display separately; never restore into commands or tool arguments. Record missed
routes, unknown outcomes and false positives separately. Keep real repository
history, raw payloads, credentials and mappings out of reports.

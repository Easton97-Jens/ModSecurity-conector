# HAProxy HTX work remaining

**Language:** English | [Deutsch](TODO.de.md)

The active route is `haproxy-htx` only. SPOP/SPOA removal is a source-retirement
change and provides no new host acceptance. See [README.md](README.md) for the
current Rust DirectEngine build and explicit native caller.

- [x] Remove transport-specific SPOP/SPOA product sources and operational examples.
- [x] Keep HTX profile ID3, shared mapping, body-policy ownership and lifecycle sources.
- [x] Select the Rust/native engine for the active host build; no observer-only WAF fallback.
- [ ] Verify the integrated checkpoint with current source/compile and exact-host evidence.
- [ ] Finish applicable HTX original/configuration/version/worker/reload/load criteria.
- [ ] Complete protocol and full-profile acceptance; do not infer Strict abort or H2/H3.

[capabilities.json](capabilities.json) separates source declarations and evidence
stages. Historical source identities and old runtime counts stay in
[SOURCE_MAP.json](SOURCE_MAP.json), [ORIGIN.md](ORIGIN.md) and existing reports.

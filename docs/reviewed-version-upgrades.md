# Reviewed version upgrades

**Language:** English | [Deutsch](reviewed-version-upgrades.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

## Current version sources and approval

The Rust workspace takes its minimum compiler version from `Cargo.toml` and
`rust-toolchain.toml`, crate versions and checksums from `Cargo.lock`, and the
selected official libModSecurity release from `.github/workflows/test-rust.yml`.
The current source selects Rust 1.90 and libModSecurity 3.0.19; `modsecurity-rs`
still checks its separate minimum compatible API version. The Parent
`ci/tooling/project-versions.lock.json` binds Framework, MRTS, Python, and the
incoming Go selection. Read the actual merged lock and matching Gitlinks before
claiming a selected revision. Framework component identities remain owned by
its reviewed source records; a matching declaration is not release acceptance.

The incoming `rust` base selects Go 1.27.5 and the legacy HAProxy overlay
3.2.28. The Rust HAProxy route still documents an older overlay selection.
Review and port the newer host contract with source, build, and runtime checks;
do not infer Rust compatibility from the legacy version bump. Incoming request
hold, phase release, and NGINX upstream changes likewise need explicit Rust
implementation or bounded evidence. Full-profile acceptance remains open.
The merge working-tree lock and generated view now select Python 3.15.3;
exact committed provenance and CI verification remain pending.

## Changing and checking a release

Review the official repository, tag, exact commit, archive digest, API/ABI and
host contract together. Keep release changes and generated compiler guides in
their owning source and generator; `scripts/generate_compiler_guides.py` owns
its generated Markdown. Preserve independent NGINX and Framework approval
boundaries. A submodule updater may propose a Draft PR, never an automatic
merge or runtime qualification.

Run the current Rust workspace target (`make test-rust`), relevant connector
builds and focused tests, source/lock provenance checks, and actual host checks
for every affected profile. Record the command, exact source and artifact,
exit status, and skipped capability. The removed C-era
`ci/tools/check-reviewed-version-handoff.py` is not a runnable Rust-workspace
gate. The surviving `ci/tools/read-framework-revisions.py` requires an exact
committed Parent SHA and matching materialized Framework/MRTS revisions. CI
must be read back on the final PR head. A clean build or filesystem check alone
is not native WAF behavior or future-release compatibility.

Privileged namespace tests use a resolved interpreter from the existing jail
runtime allowlist. Resolving a virtualenv alias does not authorize mounting its
writable parent or relaxing isolation. Old source-qualified results below retain
their original scope; they do not qualify the merged head.

## NGINX compatibility checkpoint, 2026-12-24 (historical source pair)

Fresh [official release availability](https://nginx.org/en/download.html) and
exact GitHub release assets select Mainline1.31.11 and Stable1.30.9 for additional
task-owned stock-host tests. The archives published2026-12-09 match their exact
size/SHA256; all519/504 original source files remain unchanged after configure/
build. Actual host/compiler/module/native SDK identities and the configured
ABI remain retained. Both Rust1.90.0 and Stable1.100.1 pass strict module Clippy,
the existing three unit definitions and real H1 native host tests per release.

Four lanes and independent1531 verify108 HTTP/104 native transactions/492
original events on exact published6272f71b/81c5dce5. See the
[module matrix and archive identities](../modsecurity-connectors/nginx/README.md#current-stock-host-matrix-2026-12-24)
and the existing [Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).
The native SDK is the selected official libModSecurity3.0.19; Parent Cargo.lock
and all160 selected package identities stay unchanged. H2/H3, complete C parity,
configuration/fault/soak coverage and profile acceptance remain separate.

The canonical Framework release tuple and Parent gitlink/revision projections
are unchanged. Explicit compatibility evidence supplies input to a future
reviewed release handoff; it does not dispatch the updater, merge a dependency
PR or replace a protected host's source/authorization contract.

### Native NGINX TLS HTTP/2 checkpoint, 2026-12-24

The new explicit Framework `nginx-rust-native-h2` lane reuses the four protected
stock Mainline1.31.11/Stable1.30.9 modules read-only, with their actual ELF
producers Rust1.90.0/Stable1.100.1 and native SDK3.0.19. Actual1548–1551 and
independent1552 PASS72 HTTP/68 native transactions/324 original events. Each
run has18/17/81, two initial and two replacement UID/GID65534 workers; eight of
the16 observed workers execute the native transactions. Eight verified TLS1.3/
ALPNh2 connections produce eight actual Strict/default-Off RST_STREAM code2
frames. Unaffected concurrent traffic, same-connection follow-up after the
Strict reset, Safe full-body continuation, P1/P2/P3 deny, HEAD, disabled bypass,
four outstanding streams, reload and unforced exit/resource/key cleanup pass.

Original wire receipts retain response SHA256/length/status and original stream
terminals. Trusted host URI/connection/worker records associate these with
unmodified Native IDs, Common hashes/sequences/phases and single normal cleanup.
Fresh same-launcher root-master/worker/path preflight, actual DSO/SDK maps,
host/compiler/artifact/input hashes and before/after source bindings pass.
The first Native1546 physically exercised18 requests but its final query-based
join failed because Native correctly redacts query strings. The failed receipt
and candidate sources remain retained. Unique synthetic path components fix
the fixture association; Native redaction and validators stay strict. No native
transport-abort event is inferred from the physical client reset.

Parent Rust remainsbc36454f with209 frozen source/lock files and160 selected
packages; Framework candidate runtime isef51d8a8, plus the explicitly hashed
shared WireClient. The helper adds only HEAD and explicit request Content-Type,
preserving default encoded requests. Final1553 PASS150 guards across nine CI
modules, including20 new H2 and25 prior SDK controls; legacy H2 helper1545
PASS27. The named CI guard step now explicitly sets ON_DEMAND_TESTS=1 so its
SDK loader runs. An initial combined legacy-guard import without Parent context
failed1543 and remains retained; the separate context-correct runs pass.
Generator1554 records9444 available definitions/741 sources, not9444 executed
WAF cases. Default80 selectors/100 cases, old YAML/rules/expectations, release
tuple, fallback host, Parent Framework gitlink and MRTS pin remain unchanged.

This bounded synthetic H2 fixture adds no H3/QUIC, client-abort/upstream-reset,
large/slow-body, general streaming/load/memory, complete legacy/C-differential/
configuration/fault/fuzz/mutation/version or full-profile acceptance. The source-
qualified6d570be1/b61835bc candidate remains distinct from later publication
heads and exact-head CI. Normal separate Framework/Parent publication, current
CI and both maintained PR readbacks are recorded separately. Full acceptance0/10.

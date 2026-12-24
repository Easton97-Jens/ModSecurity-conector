# Reviewed version upgrades

**Language:** English | [Deutsch](reviewed-version-upgrades.de.md)

## Ownership and approval

Framework `ci/lib/common.sh` owns the reviewed upstream identities. Parent consumers must agree with those identities, but consistency is not approval of a new release. NGINX stays outside the generic mutable-source registry; the exact ModSecurity-v3 repository/tag/commit tuple is registered. The Parent submodule updater is manually dispatched and no longer compares a candidate to a fixed shell-structure digest. It creates a Draft PR, never an automatic merge. Review the complete Framework delta and runtime checks before accepting that PR; a manual trigger is not source-code approval.

## Early consistency check

`ci/tools/check-reviewed-version-handoff.py` reads bounded regular files as data. It checks the closed source-data registry, the Framework NGINX release against its workflow and evidence writer, and the ModSecurity v3 tag/commit against the compiler-guide generator, its tests and both generated guides. It performs no network access, shell evaluation, source writes or dependency installation. Missing, conflicting, unsafe or symlinked inputs fail closed. The early quick-check runs it before expensive setup; full candidate and runtime gates remain required.

```sh
python3 ci/tools/check-reviewed-version-handoff.py --repo-root .
python3 -m unittest -v tests.test_reviewed_version_handoff tests.test_runtime_component_cache_identity
```

## Changing a release

Review the official source repository, release tag, exact commit and applicable archive digest together. After a separate Framework merge, manually dispatch the Parent updater on `master`; it validates the candidate and proposes the Framework reference and registered Parent projections, including the HAProxy runtime-test tuple, in a Draft PR. Changes to the NGINX handoff still need an atomic, separately reviewed Parent update. Update generated compiler guides through `scripts/generate_compiler_guides.py`, not by editing its generated Markdown directly. Keep the independently protected NGINX broker on its own review path. Do not change environment variables to override the reviewed source identity.

## Rebuild and runtime acceptance

The ModSecurity cache identity includes its actual source commit, submodule status, build flags, toolchain and dependencies. Apache and NGINX connector identities depend on the ModSecurity build identity. Regression tests exercise these invalidation boundaries and the expected `libmodsecurity.so.3` alias layout using synthetic files; they do not prove binary ABI compatibility. An actual upgrade still requires matching headers/library/connector builds, upstream tests and real allow/block, request/response body, callback, logging, reload and shutdown checks. A future major version or SONAME is not automatically accepted.

## Evidence and local Python

Report each exact commit, command, exit status and skipped capability honestly. Privileged namespace tests must use a resolved interpreter in the existing jail runtime allowlist, not an external virtualenv alias. Resolving that alias does not permit mounting its writable parent or weakening the jail. Passing source or filesystem tests is not a native WAF or future-release compatibility claim. GitHub CI and Sonar must be checked on the final PR head before the PR is declared ready.

## Explicit current NGINX compatibility, 2026-12-24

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

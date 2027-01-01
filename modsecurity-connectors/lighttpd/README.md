# Rust lighttpd adapters

**Language:** English | [Deutsch](README.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

`lighttpd_stock_sidecar` owns the HTTP/1.1 exchange and uses Core
`Runtime`/`RuntimeTransaction` with libModSecurity through modsecurity-rs.
Requests stream into a private disk spool before replay to one fixed origin;
responses stream progressively in 2 KiB blocks. The native patched-lighttpd
plugin is a separate opt-in adapter described below.

Build with explicit SDK include/library directories and an external
`CARGO_TARGET_DIR` using `cargo build --locked -p modsecurity-connector-lighttpd`.
The operator configuration and rules are trusted inputs. For canonical CLI
startup, use a private, effective-user-owned directory with mode 0700:

```sh
MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID=operator-run \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar" \
  --config /private/lighttpd/runtime.conf \
  --listen 127.0.0.1:8081 --upstream 127.0.0.1:8082 \
  --spool-directory /private/lighttpd/spool \
  --spool-capacity-bytes 268435456 \
  --spool-free-reserve-bytes 67108864 --timeout-ms 10000
```

CLI endpoints must be distinct literal `127.0.0.1` addresses with nonzero ports.
The first three options are required; the spool defaults to the configuration
parent. Explicit CLI startup ignores legacy input-selection environment variables.
With no arguments, select exactly one nonempty `LIGHTTPD_STOCK_RUNTIME_CONFIG`
or `LIGHTTPD_STOCK_RULES_FILE`. The latter preserves streaming native body APIs,
`phase4_mode=off` and `x-request-id`. Legacy listener/upstream variables remain:

| Environment setting | Behavior |
| --- | --- |
| `LIGHTTPD_STOCK_LISTEN` | Default `127.0.0.1:8081`; loopback only; ephemeral port zero allowed |
| `LIGHTTPD_STOCK_UPSTREAM` | Required distinct loopback socket address with nonzero port |
| `LIGHTTPD_STOCK_SPOOL_DIRECTORY` | Private 0700 directory; defaults to selected input's parent |
| `LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES` | Aggregate reserved request disk bytes; default 256 MiB |
| `LIGHTTPD_STOCK_SPOOL_FREE_RESERVE_BYTES` | Filesystem free-space reserve; default 64 MiB |
| `LIGHTTPD_STOCK_TIMEOUT_MS` | Total admitted exchange deadline; default 10000 ms |
| `MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID` | Optional trusted operator provenance; at most 80 ASCII alphanumeric/`._-` bytes; empty/unset omits it |

All numeric options are checked positive decimal values. An actual Runtime
configuration can contain:

```ini
enabled=on
rules_file=/private/lighttpd/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/lighttpd/events.jsonl
```

Both body modes must be `streaming`. Core owns configuration, ordered P1-P5,
native finalization and cleanup. Header/event budgets and the configured
128-byte transaction-ID policy apply. Transport headers are additionally
bounded to 256 fields and 65536 bytes. Event identity is connector `lighttpd`,
integration `stock-lighttpd-sidecar`, profile `lighttpd-stock`. Request headers
cannot select operator run provenance.

The spool pins a validated private directory without following symlinks,
holds its exclusive lifetime lock, and creates unlinked private 0600 files.
It reserves aggregate disk and real extents before native ingestion, checks
available blocks/free reserve, and releases reservations on every owned exit.
Full replay follows accepted P2, including native `ProcessPartial`; inspection
limits do not silently truncate the origin request. Native Reject may return
403. Resource admission may return 503. These policies are distinct. There is
no retained 1 MiB transport assembly limit.

The HTTP parser preserves header bytes/case, validates Host/origin-form targets,
rejects CONNECT/upgrades, unsupported hop headers, ambiguous framing, Expect
(417) and trailers. Chunked requests are decoded for spool/replay; responses
retain chunked, fixed-length or close framing. Interims precede final P3.
HEAD and 304 retain representation metadata; 204 has no body.

Response commitment is recorded after positive socket writes, including partial
writes followed by failure. P4 completes at actual EOS after progressive output.
Ordinary late rules continue under Off/Safe; Strict performs an observed owned
shutdown. Native response Reject remains terminal even in Safe. The final
chunk terminator is sent only after accepted P4. All fixture payload bytes may
already have arrived before a late stop; incomplete chunk framing does not
prove withheld payload or TCP RST. A host outcome is carried by the original
event type with nonempty `actual_action`, not a separate `host_action` event.
Upstream/client failures, timeouts and owned shutdown keep distinct causes.

SIGTERM/SIGINT stops admission and cancels pending local exchanges. One
current-thread LocalSet/`Rc` owner keeps native handles non-Send, with 16 local
I/O futures and backlog 64. Deadlines cover awaited operations and checks around
native/file calls; synchronous calls are not hard-preemptible. CPU workers,
hard native-hang isolation and reload remain required migration work.

Optional `STOCK_SIDECAR_RECEIPT_PATH` and a 64-lowercase-hex operator
`STOCK_SIDECAR_RECEIPT_BINDING` publish one private atomic no-replace JSON
receipt from the finalized live snapshot. Both hashes use standard SHA-256.
Allow requires completed P1-P4, cleanup and completed socket output; non-allow
retains actual contract state without inventing a host outcome. Receipts persist
neither bodies nor opaque handles, and are not an authentication mechanism.

Twenty-three component tests and seventeen actual executable/SDK tests cover
private spool/path/quota behavior, HTTP framing, real first-byte-before-EOS
delivery, Off/Safe/Strict/native Reject, large replay/ProcessPartial, receipts,
half-close/reset, timeout, signal cleanup and startup controls. Event tests
check original identities, global chain links and one cleanup per transaction;
they do not independently recompute the Common event hash. Qualification used
libModSecurity 3.0.19. Complete lighttpd-host/version/protocol/configuration,
C differential, fault/fuzz/mutation/load and multicore acceptance remain open.
Retained reference code is not retired by this checkpoint.

## Native patched plugin

Feature `native-patched` builds the actual `mod_msconnector_plugin_init` loader
entry against generated bindings from the selected external lighttpd 1.4.85
ABI-2 SDK. Stock headers and incompatible hook ABIs are refused. This artifact
contains no legacy null loader entry and uses no project C plugin or C shim.
The external server and its existing approved hook patch remain prerequisites.

Build the external SDK with the existing
`connectors/lighttpd/build/build_patched_core.sh`, following its checked-in
version/archive contract. Then select protected libModSecurity include/library
paths, an external Cargo target and build root, and invoke:

```sh
"$PYTHON" modsecurity-connectors/lighttpd/tools/build-native.py \
  --sdk-build-info "$SDK_BUILD_INFO" \
  --sdk-build-info-sha256 "$SDK_BUILD_INFO_SHA256" \
  --archive "$LIGHTTPD_ARCHIVE" --build-root "$BUILD_ROOT/native-review" \
  --jobs 4
```

The helper verifies the official archive, unchanged approved patch and patched
release bytes, generated configuration, exact host/hooks, selected native
library, compiler, Rust source and lockfile. A closed list of SDK bootstrap
outputs is separately hashed; independent reproduction of those generated
outputs is not claimed. Optional `--cargo-target` reuses a protected, exclusively
leased task cache. The review retains an immutable compiled module and an
external-module directory containing `mod_msconnector.so`. A successful build
review alone proves no HTTP behavior.

Load the reviewed module directory with the actual host's `-m` option. Native
configuration uses these global directives:

```lighttpd
server.modules += ( "mod_msconnector" )
msconnector.enabled = "enable"
msconnector.config-file = "/private/lighttpd/runtime.conf"
msconnector.request-body-gate = "pre-upstream"
msconnector.expose-host-transaction-id = "disable"
```

The existing Core configuration selects `lighttpd`, rules, events and body/phase4
policy. Request and response modes support `none` or `streaming`; buffered modes
are refused. Streaming requests require the explicit `pre-upstream` gate; a
nonempty gate with request mode `none` is refused. Strict requires streaming
response inspection. Disabled modules do not load a missing runtime file.

Thread-owned shared `HostRuntime`/`HostSession` retain the original Core runtime
through native transaction cleanup. Bindings use actual SDK structures and
typed callbacks. Memory/file body ranges are consumed synchronously, with
bounded scratch for file slices and no mutation of the host file cursor.
Reentrant host calls run after Rust borrow guards are released. P1/P2 enforce
before upstream dispatch; P3 sees parsed final headers before lent entity bytes.
Complete HEAD/204/304 metadata establishes an empty logical entity. Informational
and previous-response writes are excluded from final-response commitment.

P4 uses observed host commitment: Safe continuation follows Core policy, Strict
calls the selected native abort hook, and native Reject remains terminal under
Safe. An ordinary premature upstream EOF retains its typed cause without
fabricating EOS. Reset removes one native slot before dropping its owner;
unknown unfinished resets remain connector failures. Event identity is connector
`lighttpd`, integration `patched-native-lighttpd`, profile `lighttpd-patched`.
Optional trusted `MSCONNECTOR_LIGHTTPD_NATIVE_RUN_ID` is operator provenance;
requests cannot supply it. Exposed host IDs are an opt-in diagnostic.

The Framework's separate `lighttpd_patched_native` lane checks actual host/module/
library mappings, twelve startup controls, 22 HTTP cases/22 original transactions/
108 original events, rule outcomes, native limits, actual client-prefix-before-EOS
Safe/Strict decisions, upstream truncation, recovery and unforced cleanup. Stable
and actual Rust 1.90 runs use libModSecurity 3.0.19. This qualifies bounded
single-process, identity-encoded H1 only. Full version/protocol/configuration,
reload/worker/multicore, encoding, C differential, fault/fuzz/mutation/load and
hard native-hang acceptance remain required.


## Rust host ABI-2 owner and native test-link checkpoint (2027-01-01)

The opt-in development feature `native-rust-host-abi2` enables `native-patched`
and selects the Parent owner registry and `Box` slot helpers. It binds the actual
external SDK through `LIGHTTPD_HOST_SOURCE`, `LIGHTTPD_HOST_BUILD` and
`LIGHTTPD_HOST_CLANG_ARGS`; the last names a file of NUL-separated Clang arguments
preserved in their admitted order. Without this feature, the legacy build/reset
paths and the three existing native test definitions remain byte-identical.
This checkpoint changes no dependency declarations or lockfiles.

The additional opt-in feature `native-rust-host-test-link` enables
`native-rust-host-abi2` and reads `LIGHTTPD_HOST_TEST_LINK_ARGS`, an absolute
filename containing NUL-terminated UTF-8 link arguments. The helper validates
the ordered 56 genuine host objects, ordinary Rust host-ABI archive, permitted
retention names and existing library suffix. Object basenames may retain their
original form or have exactly two ASCII digits and a hyphen prepended. The
selected producer binds the actual object/archive hashes, SDK and compiler;
filename validation alone does not authenticate those inputs. The server-main
rename is confined to a separate test-link copy of the real object.

With those genuine inputs and the selected SDK configured, the Parent library
suite uses the normal Cargo entry point:

```sh
cargo test --locked --offline --lib -p modsecurity-connector-lighttpd \
  --no-default-features --features native-rust-host-test-link
```

The qualified source projection passed all 15 library tests on physical Rust
`1.100.1`: nine unchanged target tests, four existing view tests and two
stock/patched tests, with zero failed, ignored or filtered. A bounded independent
readback confirms the actual test names and genuine link inputs. Separate
all-target Clippy passed with `-D warnings` using lighttpd `1.4.85`, libclang
`21` and libModSecurity `3.0.19`. These results retain their recorded source
identity; publishing the files is not another native execution.

`tests/host_test_link.rs` preserves all eleven std-only parser cases as an
automatic Cargo integration test, using the same build helper through a relative
path and retaining an `emit` function reference. The unchanged cases previously
passed on physical Rust `1.100.1` and `1.90.0`. The integrated public harness
now also passes all eleven cases with `rustc --test -D warnings` on both
compilers; the matching Cargo invocation remains a separate check. Four owner-slot methods also retain
their earlier successful runs on both compilers. The
[migration Change Record](../../reports/audits/change-records/CR-20261230-rust-profile-completion.md)
records the actual commands, earlier counting error and evidence boundaries.

A separate real link step produced the host and both external module DSOs and
verified 33 Rust exports, 20 genuine C aliases and `main`. Normal Parent
`cargo build --lib` with `native-rust-host-abi2`, without the test-link feature,
also produced the native Rust module (`619c4a1d`, 1687440 bytes). Independent
review verifies the host/DSO outputs and unchanged original inputs. A separate
dynamic-symbol check confirms all 33 Rust exports and 20 C aliases in the host,
and the module loader entry without a bundled host implementation. No host was
executed.

This remains a development route. Full native MSRV qualification, Rust-host
builder/Framework consumer integration and HTTP/profile acceptance remain open.
The legacy build entry above retains its original scope. Full migration
acceptance remains **0/9**; the public `lighttpd-patched` profile remains one
of nine.

## lighttpd original P1 catalogue source integration (2026-12-29)

The combined Main source tree now carries `connector_native_tests/lighttpd_catalog.py` and its reviewed producer
tests. This integration preserves all existing Main Apache/MPM, HAProxy,
Traefik buffered-action and NGINX H3 code, reader text and open requirements.
The two lighttpd preparation hooks retain all previous execution statements
in order; no validation or runtime guard changes. Main keeps its 126 existing
Framework sources and 316 Parent paths, adds the two real catalogue callers,
and therefore declares 128 Framework plus 316 Parent inputs in all 14 unchanged
Rust rows: 444 references each, 13 core and 1 offline. Default 75 selectors/98 cases
and the recorded Framework/MRTS/version pins remain unchanged. The official
archive now records 10259 retained definitions in 769 sources.

The combined source integration passes 97 focused source methods, Ruff on 7
affected Python files, syntax/import, official Rust/default binding checks and
the official archive author/check. These are source checks. Native/HTTP/Cargo
runs are not part of this integration; Main Canonical waits for Root's new
checkpoint, and shared Rust compilation remains separately scheduled.

The following capsules preserve their exact original dated source, failure and
runtime sections from the frozen component reader bytes. Their smaller
historical source-graph counts and source-validation totals belong to those
recorded stages. Their qualified host runs retain the isolated producer pairs
printed in the capsules; later reader heads and this combined Main do not
inherit a new host qualification. Full-profile acceptance remains 0/10.

### Original P1 catalogue source candidate (2026-12-29)

The Framework now provides an explicit `connector_native_tests.lighttpd_catalog`
caller for separate `--route stock` and `--route patched` original-case runs.
It preserves both original No-CRS P1 YAML definitions, rules/preamble, input
bytes, HTTP 403/429 expectations and audit IDs 1100001/1100002/messages. It adds
no request correlation header. Stock uses a fresh one-shot service for each
case and binds Core fallback `lighttpd-1` through the owned process/event file/
snapshot; patched joins its native response ID and host PID. Existing Stock
429 `rate_limit` and patched `deny` host actions remain distinct.

The minimal existing host-preparation extracts preserve all original statement
sequences and checks, including 12 patched configuration controls. Both routes
retain streaming body modes and refuse buffered-P2 cases before native work.
The [Framework native caller documentation](../../modules/ModSecurity-test-Framework/connector_native_tests/README.md)
provides the explicit profiles, original paths, build-review/SDK/source
prerequisites and command. Default75 selectors/98 cases are unchanged.

This increment changes Framework callers and paired reader documentation;
Parent Rust, SDK, dependencies and version/pointer contracts remain unchanged.
The 43 focused methods (16 new/27 existing) pass, including original request
serialization, audit failure, event ownership/normal cleanup and one-shot
process sequencing. Native/compiler builds, hosted original-case execution,
canonical acceptance, independent review and publication have not run for this
candidate. Earlier host evidence stays at its original source pair. Coverage
is NOT_RUN because the already-owned environments lack `coverage.py`; no tool
is installed. Full-profile acceptance remains 0/10; stock protected attestation,
P2 buffering, Strict/late action, threads, reload and whole-heap claims stay open.

The two affected real metadata guards also pass: 45 focused methods in total.
Official Rust/default binding checks and archive generation/check pass with
125 Framework sources, 311 Parent sources and all 14 rows referencing the exact
436-source graph. The archive records 10181 available definitions/767 sources,
not executed WAF cases.




### Stock snapshot expectation follow-up (2026-12-29)

Historical native evidence stays at Parent `a25c0906` / Framework `0ef8a501`.
The Stable Rust 1.100.1 patched original-case run passed with two HTTP requests,
two native transactions, six events, two normal P5 cleanups and zero origin
requests. The first Stable stock run completed all seven preparation stages,
both original HTTP 403/429 and audit 1100001/1100002 assertions, six events and
two normal P5 cleanups in separate sidecar processes. Its overall result remains
FAIL: the final 429 snapshot reports `engine_decision=rate_limit`, while the new
caller requested `block`. Both original failure packages, including the earlier
private `nlink == 1` assumption failure, remain retained without relabelling.

This source-only correction changes that one caller argument to `rate_limit`
for the original 429 status and `block` otherwise. The shared strict snapshot
verifier, original YAML/rules/requests/audits/status expectations, Stock
`contract_action=rate_limit` and patched host action `deny` remain unchanged.
Two genuine RED regressions exercise the actual Stock execution and snapshot
reader with the unchanged strict verifier; identical test bytes then pass GREEN.
A wrong 429 block snapshot remains rejected. These two source checks accompany
the unchanged 45 methods. The source graph remains 125 Framework plus 311 Parent
inputs across all 14 rows, with 75 default selectors/98 cases and 13 core plus
one offline row. No native/Cargo/retry or canonical run is part of this source
correction; historical patched PASS does not qualify its new source revision.
Independent Root review, checkpoint/canonical verification and a separately
authorized stock retry remain pending. Full-profile acceptance remains 0/10.




### Original lighttpd P1 YAML results on both physical compilers (2026-12-29)

This dated result follow-up completes the two-case native milestone described
above. It reuses the unchanged `deny_header_marker_403.yaml` and
`deny_with_alternative_status.yaml`, with original rules, requests, headers,
expectations, normalizers and audit rule IDs `1100001` / `1100002`. Four passing
HTTP/1.1 tuples execute these **2 definitions 8 times**: **8 HTTP, 8 original
native transactions, 24 original events, 8 normal P5 cleanups and 0 origin
requests**. No request correlation header or readiness HTTP request is added.

All rows use external lighttpd **1.4.85** and libModSecurity **3.0.19**. The
physical compilers are Rust **1.100.1 (20ddd0171 2026-11-25)** and
**1.90.0 (1159e78c4 2025-09-14)**. Counts and PIDs below belong to each stored
runtime receipt; the earlier failed attempts are excluded from these totals.

| ID | Route | Physical Rust | Runtime Parent / Framework | HTTP / TX / events / normal P5 / origin | Body bytes 403 / 429 | Native PID 403 / 429 |
| --- | --- | --- | --- | --- | --- | --- |
| P-S | patched | 1.100.1 | a25c0906 / 0ef8a501 | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 3763738 / 3764007 |
| S-S | stock | 1.100.1 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 4122931 / 4123046 |
| P-M | patched | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 435859 / 436113 |
| S-M | stock | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 684098 / 684190 |

`P-S` retains historical Parent `a25c0906c2a6f3364c68b92a06cfd589e794a68e` /
Framework `0ef8a50196ae4429f529649d1ca7ee84160f97ec`. The other three runtime
rows bind Parent `aa461499b14e5b8c7e8fd3271985f55b9f864637` / Framework
`d5027f5b50d5215bb7958563667c3584e37ea74c`. Their shared Parent Rust source is
`8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`;
`P-S` has Framework native-source digest
`94c602513205a940d6938d186020a75f8b3f49dc309a1f9df31b8be928618096`, while
the three later runtime callers bind
`9ecdb75afe8e872f88ef6c36f4e0f819c88dd210dd9ee502fb579555396b0d8d`.
The Stable Stock ELF was physically produced before the caller correction, at
the historical pair with the same Rust bytes; its later runtime receipt keeps
its own caller/source identity. This is not a new four-row qualification of
current Main or of a later documentation commit.

| ID | Selected ELF SHA256 | Build/production receipt SHA256 | Independent artifact review SHA256 |
| --- | --- | --- | --- |
| P-S | `1b155d7c6dd623bfc6cc84926f011b9c0bab0bfd21b3af0259b9a4aae50b4757` | `f726030c40177a0309924c31b4c8f18859fbf01196acba47f6f551177f54d4c7` | `81b5f69006c1f18af0b6f56531d1ffe8e9fcad784f75e3fa266f3cf1bb31db0c` |
| S-S | `5585359729bce8b8016452feac5032ae88fc20ef7f916d88cb7390d69a038b44` | `9bbe05930b040757f0bc6fa3e1a99c83eb03225dbcc70501922afc638cac2804` | `ee9a6df538782acf756863d81a1c232c6977ac6c76385902f6ed672a23577641` |
| P-M | `7e23b49ca180059d1bc51fd5e1dca58e771e5c22a16e61294c83923804c09011` | `68c13346aca8252c667b19c6c975fd0bd77070f0d0dc41bc70086dba405d9ff5` | `f351a36b6105668162ff225c16d66ed11541e862805c0212d9c0d9b70a59802d` |
| S-M | `fb7f834aba7b27bd65b48a417c1d080410d8f891f277109e755b805c84742e1a` | `eea0e4ac1a3604e236a675ca9ff13564640a9e2c4efba17ac356dfd4e140b515` | `0a1aa4abb2b0410bafef9d131e3de974075ae69c53ba8f84cfbe71dd7d6f3ed9` |

The patched build receipts are the actual ABI-2 build reviews. `S-S` identifies
the read-only metadata follow-up to its original Cargo production; `S-M`
identifies the one new Stock production result. Their independent artifact
reviews are separate from the unchanged Stock C-host review
`4311a9dd704881736d671f39935db836c676fba28a96503746d4034e336cafbb`.
All selected SDK libraries bind
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.

| ID | Raw summary SHA256 | Independent raw review SHA256 |
| --- | --- | --- |
| P-S | `4f6823842174b7f10ef2bf5af959c52ba18217fb1270a3c56df569ee53c3bb77` | `4a1a6b6eea0eafcdeb09a7b9dfd67972c3d4d404a53f9473599b76b38433a7cb` |
| S-S | `e4c94a82f3e127fcc643eaada3da7eef2a4406eb88a9fc024d47df921e547851` | `dd8feb74dc32220c09e3b95f053e77748fa9bf9448639266bebfe3456d618980` |
| P-M | `b33e46e2caab6dd0b9d81dea684626415310a936cde8373accf042b5966f10b5` | `7c7d62bef2a0a2f57ffb262bf3834975ea7147c5d21f4e666d308e8fc904bebd` |
| S-M | `b505e146d3e4f3714110db53eb3be540706e144868f273723c40836b8e6fecbf` | `46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2` |

Patched receipts retain the full **158 / 174-byte** bodies; Stock retains both
complete **0-byte** bodies. Original body/framing/status assertions, audit
messages/rule IDs, exact materialized rules and native FNV chains pass. In Stock,
`lighttpd-1` is local to each separate one-shot sidecar process: correlate the
original method/URI and case through its actual PID, event file, receipt binding
and individual schema-2 snapshot. Never join repeated IDs across these PIDs.

| ID | Original status | Native owner PID | Native TX | Individual snapshot SHA256 |
| --- | --- | --- | --- | --- |
| S-S | 403 | 4122931 | `lighttpd-1` | `79b8583eb23a981ad24b0b36104bfb6ac13423bb18b77360509b5fb0f8f70098` |
| S-S | 429 | 4123046 | `lighttpd-1` | `269fc069eb253375f5a55f04d7a45f5601741050ddd98c2fbfddf83f6d4b5f3f` |
| S-M | 403 | 684098 | `lighttpd-1` | `9101fb5e0dca9e87b8e91530189402ae75662c41e67f920c90310a76d859a067` |
| S-M | 429 | 684190 | `lighttpd-1` | `7143b02c0df2e41c61ba7124e06253b8432301908f98b61602f7085a9c8485c5` |

The Stock 403 snapshot is `engine_decision=block`, `contract_action=deny`; the
429 snapshot is `engine_decision=rate_limit`, `contract_action=rate_limit`.
Patched native host actions remain `deny` for both original statuses.

The independent four-row aggregate
`3cc61e107fa132a220827bb0278532db6fcaf292824e74583957696867ffc343`
records **404 physical comparisons / 337 files**, including all four raw
manifests and existing original-assertion/FNV/audit/rules/snapshot readers.
Primary Stock MSRV review
`46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2`
retains source-read cutoff **2026-12-29T11:45:54.904735Z**. The aggregate is a
read-only review of recorded exchanges, not another native run.

Stock MSRV production took **17.517s**, with **4** actual compile lines. Its
subsequent public CLI executed both unchanged mandatory Cargo actions—service
`build --locked` and the exact `engine_lifecycle` SDK-identity test—and each
actually reported **0** new compile lines. Patched MSRV production retains
**54** compile lines / **30.44s** Cargo time; its later mandatory SDK guard
compiled **1** unit and passed **1** test, with **17** filtered out. Reuse counts
are observed log facts, not an assumed cached result.

The retained source correction passed **47** focused methods and independent
source review
`83e8a76db784dadd821ea20091cbbf0ae2c1d4fb1e19cacdfd06edf73082f640`.
Its genuine canonical PASS log is
`e23d64d468c3936303d3c092bd1d4452b4ba1c6d2b48650d8a5b1e53ed924aee`
(**74.957s**); normal component publication is recorded in
`a846edceaf8dfb774faaa5c2d9615287a2e2caf6cc13d27ed6a3824dbb64dfcd`.
These source/canonical/publication checks are historical and are not rerun by
this reader-only update. Coverage remains NOT_RUN without an installed
`coverage.py`; no coverage percentage is claimed.

The original snapshot-expectation FAIL, private `nlink == 1` STOP, first MSRV
`PRIVATE_MONITOR_ABORT` from the ephemeral `.global-cache-journal` reader race
and private reader-path/schema failures remain retained. The **684** partial
files stay in their unchanged archive
`f97feab5fca108bb7d80040a57fdd25b23f0faa7d953c3a5b5b9e30fc9652cd3`.
No failed receipt is relabelled PASS, and no C/Rust/SDK defect is inferred from
those caller/observer failures.

Root closed the native window with
`69e6d9ea0f5416564a3ece97301d77e6450e736f1e3f7c7c5f6793760df90697`: owned
native/host/Cargo/CLI processes and sessions are **0**, actual owned ports are
gone, and no further Lighttpd start is scheduled. Root handed the serial Cargo
Home writer lease to Envoy. Only individual raw files and selected artifact
records are frozen; **the complete Home and targets remain unsealed**. Stored
live mappings qualify the recorded **UID0** execution context and PIDs only,
with no nonroot or general process-isolation claim.

All **38** recorded SDK bootstrap inputs retain their hashes, but independent
bootstrap reproduction remains unproved. The SDK still maps system PCRE
outside its full prefix, so complete SDK dependency closure is not established.
No code, guard, original case, default selection, inventory/archive or revision
pin changes belong to this result-documentation step. No new whole-Main, P2,
threads, reload, load or full-profile qualification follows. **Full-profile
acceptance remains 0/10**; the wider migration remains unfinished.

## Importing an existing Rust-host ABI-2 build review

`tools/build-rust-host-abi2.py` validates an explicitly selected existing Rust
host review through the Framework Rust-host reader and copies its exact bytes
to a fresh external build directory. It does not compile, link, start a host,
change historical producer identities or grant runtime acceptance. The current
Parent/Framework execution context and source binding must already be valid;
the internal profile is `lighttpd-rust-patched-native`. The ordinary native
compiler, SDK, preflight, configuration and later runtime requirements still
apply to execution through the Framework lane.

Select a private physical manifest and its SHA-256 explicitly:

```json
{
  "schema": "lighttpd-rust-host-import/v1",
  "review": {"path": "/private/builds/rust-host-review.json", "sha256": "<64 lowercase hex characters>"}
}
```

```sh
"$PYTHON" modsecurity-connectors/lighttpd/tools/build-rust-host-abi2.py \
  --import-manifest "$RUST_HOST_IMPORT_MANIFEST" \
  --import-manifest-sha256 "$RUST_HOST_IMPORT_MANIFEST_SHA256" \
  --build-root "$BUILD_ROOT/rust-host-import"
```

The imported review retains all nine typed stage receipts and their original
source/context/raw-receipt references. The current import adapter is a separate
identity. The reader checks the 340 source members, original and transformed
58-object tuples, generated-source provenance, actual SDK/module/archive,
selected 23-symbol binding and six C delegates, and three measured link
receipts. Ordinary archive linking requires all 33 explicit Rust roots plus
the corresponding actual unique text-symbol proof; source-call and runtime
callback completeness outside the selected scope remain unproved.

Import success returns the selected review path and digest with
`imported=true`, `fresh_build_performed=false` and `http_executed=false`. It
establishes build-only selection. Original HTTP cases, phase and byte-range
behavior, owner/P5/cleanup and independent live no-CRS provenance remain
separate host/profile requirements. Full migration acceptance remains **0/9**.

# Change Record: CR-20261203-b10-decoder-unit-tests

**Language:** English | [Deutsch](CR-20261203-b10-decoder-unit-tests.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-b10-decoder-unit-tests |
| Date (UTC) | 2026-12-03 |
| Base revision | `bb79ec445c96c52a04a45551e39c15dd42347f24` |

## Motivation and problem statement

Review item B10 asked for unit tests of the request parsers next to the
fuzzers. The Common authorization request parser got its unit test in #492.
The Traefik native engine protocol decoders and the HAProxy SPOP payload
decoders still had fuzz coverage only (Framework #218, Parent #484). A fuzzer
finds crashes and sanitizer reports; it does not check that a decoder accepts
the right input, maps it to the right values or rejects a malformed shape.

## Acceptance criteria

- `connectors/traefik/tests/traefik_engine_protocol_test.c` includes
  `traefik_engine_service.c` and runs table cases through:
  - `traefik_engine_receive_frame` over a socket pair: valid frames, magic,
    version, reserved flags, payload limit, EOF and truncated frames;
  - `traefik_engine_parse_begin`: field mapping, required and optional fields,
    every length limit at and over its bound, embedded NUL, header count and
    entry mismatch, header name and value syntax, trailing and missing bytes;
  - `traefik_engine_parse_response_headers`: status range 100 to 999, version,
    headers, trailing and missing bytes;
  - `traefik_engine_parse_outcome`: size, action range and unknown flags.
- `connectors/haproxy/tests/haproxy_spop_payload_test.c` includes
  `haproxy_spop_diagnostic_runtime.c` and runs table cases through:
  - `read_varint`: hand-computed SPOP vectors, truncation, an eleventh byte, an
    overflowing final byte, the final byte at shift 60 (accepted at `0x00`,
    rejected at `0x10`, whose bits would shift out without overflowing the
    sum) and a round trip of boundary values;
  - `parse_hello_payload`: required keys, frame size clamping and minimum,
    versions, healthcheck, unknown keys and types, truncation;
  - `parse_notify_payload`: request, response and response-body messages,
    unknown messages, trailing bytes, missing and duplicate arguments,
    response arguments on a request, ports, addresses, request ID rules,
    target length and NUL, HTTP version, binary and text header collections
    and their agreement, body length types and bounds.
- Accepted cases check every decoded value; rejected cases check that no
  decoded state remains. Each payload is passed in an exactly sized heap
  copy, so the sanitizer build reports any read past its end.
- `make test-common-unit` builds and runs both tests with the existing Common
  tests, in a plain and an ASan/UBSan build. The workflow
  `common-runtime-concurrency.yml` also runs for changes to the tested
  decoders and their tests.
- Each test fails when a guard it covers is removed (mutation check).

## Implementation decision and rationale

- The tests live next to their connectors. The Common architecture check
  rejects any include of `connectors/` from a C file under `common/`, so they
  cannot sit in `common/tests/`. The existing runner stays the single entry
  point and now takes repository-relative test paths and per-test sources.
- Each test includes the connector translation unit with a literal relative
  `#include` and renames its `main()` with a macro, as the Framework fuzzers
  do. The static decoders run unchanged.
- The runner builds every linked source with `-Wconversion`.
  `common/runtime/response_companion_transport.c` had not been built with it
  before and reported one narrowing assignment
  (`payload[1] = success ? 0U : 1U`). An explicit `(unsigned char)` cast
  fixes it; the stored value stays 0 or 1. This is the only product source
  change.
- CI builds with GCC. Clang's `-Wconversion` also reports enum-to-int sign
  changes, and existing HAProxy sources contain two
  (`haproxy_modsecurity_binding.c`, `haproxy_spop_runtime_native_bridge.h`).
  They stay unchanged here; the runner header and the Common README state
  that the SPOP test needs GCC.
- The SPOP test encodes payloads with its own varint encoder that follows
  HAProxy's `encode_varint`. Two hand-computed vectors (`F0 00` = 240,
  `FC F0 06` = 16380) anchor it, so the test does not reuse the agent's
  encoder to check the agent's decoder.
- A truncated Traefik frame is reported as EOF, not as a protocol error; the
  caller then cancels the transaction. The test asserts only that no frame
  and no payload is returned, and leaves that classification unchanged.
- Both source maps list the new test files. The Common README now gives the
  31 cases the authorization request parser test runs (it said 30).

## Changed files

- `.github/workflows/common-runtime-concurrency.yml`
- `Makefile`
- `common/README.md`
- `common/README.de.md`
- `common/runtime/response_companion_transport.c`
- `common/tests/run-unit-tests.sh`
- `connectors/traefik/tests/traefik_engine_protocol_test.c`
- `connectors/traefik/SOURCE_MAP.json`
- `connectors/haproxy/tests/haproxy_spop_payload_test.c`
- `connectors/haproxy/SOURCE_MAP.json`
- `reports/audits/change-records/CR-20261203-b10-decoder-unit-tests.md`
- `reports/audits/change-records/CR-20261203-b10-decoder-unit-tests.de.md`

## Commands executed

All runs used the pinned libModSecurity from
`make prepare-runtime-components` (`RUNTIME_COMPONENT_TARGET=shared`); its
PCRE2 resolves to the pinned prefix, not to the system library. Outputs stayed
outside the checkout.

- `OUTPUT_ROOT=<run dir> make test-common-unit` (GCC): pass, plain and
  ASan/UBSan. Runtime companion capacity PASS (pending 64, total 128);
  authorization request parser 31 cases, 0 failed; Traefik engine protocol
  decoders 60 cases, 0 failed; HAProxy SPOP payload decoders 77 cases,
  0 failed. The first run stopped at `-Werror=conversion` in
  `response_companion_transport.c:545`; the cast above fixed it.
- `CC=clang sh common/tests/run-unit-tests.sh`: the Common tests and the
  Traefik test pass; the SPOP test stops at the two existing enum sign
  conversions named above.
- Mutation check (local script; each mutant removes one guard from a copy of
  the connector source and rebuilds the matching test): 12 of 12 killed.
  Traefik: header value control bytes, BEGIN trailing bytes, frame reserved
  flags, OUTCOME flags, response status upper bound. SPOP: NOTIFY trailing
  bytes, duplicate arguments, port range, bytes after the `headers_bin`
  terminator, response arguments on a request, HELLO minimum frame size,
  varint shift range. The first run left the varint shift-range mutant alive,
  because the sum overflow guard also rejected the `FF ... 7F` vector; the two
  shift-60 vectors were added and kill it.
- `make check-repository-architecture check-common-security-contract
  check-ci-security-contract check-bilingual-docs check-doc-links
  check-haproxy-common-adoption check-traefik-common-adoption
  check-i10-common-callers check-i10-haproxy-callers check-i10-traefik-callers
  check-haproxy-spop-event-sink check-runtime-path-policy
  check-common-flow-integrity`: pass.
- `make check-common-memory-safety` and
  `make -C connectors/haproxy build-spoa-runtime` (`BUILD_ROOT` outside the
  checkout): pass; the production SPOA agent builds without warnings.
- `ci/tools/spdx-headers.py --check`, `git diff --check`, `shellcheck` on the
  runner, `actionlint` on the workflow: pass.
- `gitleaks dir` on each new or changed file: no leaks.

## Security impact

None on product behavior. The cast in the companion transport keeps the
stored byte value. The tests pin fail-closed rejections at the two local
protocol boundaries: frame and field limits, header syntax that could split or
inject headers, duplicate or out-of-message arguments, request ID rules that
keep correlation keys distinct, complete request targets and varint values
that do not fit in 64 bits.

## Runtime evidence

Local decoder code with the real libModSecurity linked; no host, connector
process or CRS traffic.

## Known limitations

- The tests cover the payload decoders. The Traefik dispatch state machine
  and the SPOP frame loop stay covered by the existing contract tests and the
  fuzzers.
- With Clang the SPOP test does not build until the two enum sign conversions
  in the HAProxy sources are made explicit.
- Further unit tests of `msconnector_runtime.c` (also named in B10) are not
  part of this change.

## Remaining risks

A decoder change that keeps all table cases green can still change behavior
for inputs outside the tables; the fuzzers cover that space.

## Checks not run and rationale

- The workflow step has not run on GitHub yet; it runs on this pull request.
- `make check-generated-report-layout` fails on registry outputs under
  `reports/testing/generated/`, which are retired from the tree; this change
  does not touch them.
- The Framework's `check-change-records.py` applies the Framework template; it
  reports every Parent Change Record, this one included. The Parent contract
  is `check-bilingual-docs`, which passes.
- `make check-connector-parser-fuzz` runs randomized fuzzing only as an
  explicitly authorized campaign (`ON_DEMAND_TESTS=1`); it was not started.
- `make check-haproxy-c17` needs runtime downloads and builds
  (`ALLOW_RUNTIME_DOWNLOADS=1`, `ALLOW_RUNTIME_BUILDS=1`) and was blocked.
  The production SPOA build above compiles the changed transport file.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.

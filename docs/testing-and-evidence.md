# Testing and evidence

**Language:** English | [Deutsch](testing-and-evidence.de.md)

## Scope

Testing distinguishes structural checks, build/configuration checks, focused
host traffic, full-lifecycle execution and evidence validation. Passing one
layer does not imply that another layer passed. This guide describes the
selected HTTP/1.1 contracts and retained specialist interfaces; it does not
establish current readiness, production approval, CRS completeness, a complete
matrix, HTTP/2, HTTP/3 or strict acceptance of every connector.

The single [active inventory](../modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json) selects
normal local, CI and scheduled behavior. The closed five-profile
<code>all-connectors-no-crs.yml</code> baseline selects Apache, HAProxy, Envoy,
Traefik and lighttpd; NGINX has its separate protected exact-head path. Selected
CRS checks have their own profile IDs and evidence. Neither a five-profile
aggregate nor a successful sibling profile supplies an unobserved host result.

## Active cases, admission and archived specialists

All automatic functional paths share **100 expanded standard cases / 77 execution selectors** in the schema-5 [inventory](../modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json). This includes harness/validator controls and the existing two offline acceptance-control cases. Connector E2E remains 26. No historical host-acceptance/matrix/oracle campaign or new qualification is opened.

The current inventory catalogues **2,644 expanded offline cases / 1,156 execution selectors** for explicit on-demand selection. These counts describe available entries, not observed executions or passing results. All on-demand entries are excluded before default group/module/case/execution filtering and Python discovery. They are not an automatic budget exception. Explicit `--on-demand` plus a group/case/execution selector is required for these runner entries. Module-wide specialist interfaces retain `ON_DEMAND_TESTS=1` for a separately requested assessment. Useful sources and original evidence remain preserved; omission from standards is not a PASS or proof of retained automatic coverage.

Full source-digest, schema, duplicate/reference, exact-selector and expanded-case validation remains before execution. The shared source pool, 2 MiB inventory limit and Python process/network guard remain. A standard inventory above 100 is rejected rather than truncated. The generated [archive](../modules/ModSecurity-test-Framework/connector_suite/reports/testing/test-selection-archive.generated.json) now classifies only the standard section as automatically selected. Its definition counts are not expanded case counts.

Sonar retains the authoritative source/scanner/security pipeline and real Quality Gate wait. The earlier separate automatic Python/Go/Common coverage catalogs are now explicitly on demand and absent from automatic workflows. This closes the shared-budget bypass; tests and their assertions remain in source. Coverage was later removed from security and merge acceptance by the user. `sonar.coverage.exclusions=**` changes coverage applicability only; security, reliability, maintainability and duplication analysis remain.

Source scope excludes only root `modules/**` and `reports/**`, preserves Python/Go TEST and all CFamily MAIN classification, and includes nested report generators and YAML fixtures. SCM ignores do not silently reduce it. Configured scope, actual analyzer support, a build, host execution and terminal server acceptance are distinct evidence layers. Current bounded closure evidence and earlier revision-bound results are recorded in [PR #382 status](https://github.com/Easton97-Jens/ModSecurity-conector/blob/48c4672dc07458411288570515bb8357f1e9e581/docs/pr-382-merge-readiness.md).

## Test layers

| Layer | Typical target | Establishes | Does not establish |
| --- | --- | --- | --- |
| Documentation and contracts | <code>make quick-check</code>, <code>make lint</code> | Source, schema, link, language, and contract consistency | Live host traffic |
| Build | <code>make build-&lt;connector&gt;</code> | A selected build stage | Config load or request/response behavior |
| Configuration | <code>make check-config-&lt;connector&gt;</code> | Selected configuration can be parsed or loaded | Runtime behavior |
| Focused smoke | <code>make runtime-smoke-&lt;connector&gt;</code> | The narrow host exercise documented by the target | Full lifecycle or catalog completeness |
| Full lifecycle, on demand | <code>ON_DEMAND_TESTS=1 make full-lifecycle-&lt;connector&gt;</code> | Selected profile plus artifact production | Production readiness or all protocols |
| Evidence validation | <code>make evidence-check-&lt;connector&gt;</code> | Existing run artifacts meet that validator's contract | A new host run |

The placeholder <code>&lt;connector&gt;</code> is exactly one of Apache, NGINX,
HAProxy, Envoy, Traefik, or lighttpd in lowercase target form.

## Core commands

| Goal | Command pattern | Boundary |
| --- | --- | --- |
| Fast repository validation | <code>make quick-check</code> | Does not start every host or create canonical evidence |
| Explicit specialist aggregate candidate | <code>ON_DEMAND_TESTS=1 NO_CRS_RUN_ID=&lt;run-id&gt; make full-lifecycle-all-connectors</code> | Produces candidate artifacts only |
| Aggregate core validation | <code>NO_CRS_RUN_ID=&lt;run-id&gt; make check-six-connector-core-completion</code> | Reads finalized evidence for that run ID |
| One configuration check | <code>make check-config-&lt;connector&gt;</code> | Does not send traffic |
| Bounded fuzzing, on demand | <code>ON_DEMAND_TESTS=1 make check-common-http-header-fuzz</code>; <code>ON_DEMAND_TESTS=1 make check-connector-parser-fuzz</code> | The second target needs the pinned libModSecurity (<code>MODSECURITY_INCLUDE_DIR</code>, <code>MODSECURITY_LIB_DIR</code>) and fuzzes the authorization HTTP parser, the Traefik engine protocol and the SPOP payload decoders. <code>fuzz-common.yml</code> runs both daily. A pass covers the stated duration only, not the absence of defects |

<code>NO_CRS_RUN_ID</code> is a filesystem-safe, non-secret identifier. It
binds artifacts to one invocation; it is not a result label or a promotion
mechanism.

## Cases, rules, and protocol boundaries

The Framework owns all tests and test infrastructure: YAML cases,
Common/connector tests, native/Go tests, host test adapters, fixtures,
admission, provisioning, orchestration, evidence processing and report
generators. Parent owns productive code/configuration, build and delivery,
and small pinned Make/CI entrypoints. Test rules belong to Framework;
productive rule inputs remain explicit product inputs.
[The test interface](test-ownership-migration.md) separates `TEST_ROOT`,
`CONNECTOR_ROOT`, exact revision, profile and external output. Schema 5 pins
Framework test sources and snapshots selected product sources separately.
Repository-owned No-CRS rules and IDs remain separate from OWASP CRS.
Preparation or source code does not establish CRS, HTTP/2 or HTTP/3 behavior.

| Topic | Required evidence |
| --- | --- |
| P1/P2/P3 | Selected host traffic, matched result records, and profile-appropriate events |
| P4 | Phase-specific artifacts plus the actual commit/EOS boundary |
| First byte before EOS | Synchronized timing or transport observation, not merely a completed response |
| No full response buffering | Source and/or host observation that excludes a connector-owned complete response buffer |
| Protocol claims | Explicit protocol client, host, and artifact evidence for the stated protocol |

## Evidence model

Canonical evidence is run-scoped. It identifies the connector, selected
profile, rules, run ID, effective configuration, status, and required result
and event records. Raw invocation-local output is not automatically promoted:
normalization and validation must preserve provenance and the selected
capability boundary.

| Artifact class | Purpose | Privacy and retention rule |
| --- | --- | --- |
| Result records | Record case status and observable response facts | Keep payload-free fields and scoped IDs |
| Event records | Explain phase, action, limits, and late/commit context | Do not include request or response bodies |
| Effective configuration | Bind a run to selected non-secret inputs | Redact secrets and host-private values |
| Logs and transport observations | Support a stated debugging or timing claim | Keep only the minimum required metadata |

Do not commit credentials, cookies, authorization values, private keys,
certificates, raw request bodies, raw response bodies, or local runtime output.

### Archived NGINX configuration-only specialists

The retained configuration-negative contracts below are on demand, outside
normal active selection. Their historical receipts keep their original revision;
the active callback On/Off cases do not rerun or qualify these negatives.

The closed `invalid_boolean` and `invalid_size` configuration contracts use
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/run-nginx-configtest.py`. An actual `nginx -e stderr -t`
must reject `modsecurity maybe;` with exit 1 and both `"modsecurity" directive`
and `invalid boolean value` diagnostics. The Required ID `invalid_size` is
retained but explicitly migrated to removed-API rejection: the formerly valid
input `modsecurity_phase4_body_limit 1048576;` must produce exit 1 and
`unknown directive "modsecurity_phase4_body_limit"`, classified as
`removed_directive`. This is not an engine response-limit test. An unrelated
module-loading failure, wrong directive, missing diagnostic, timeout, or wrong
exit is not a passing negative test.

Each invocation requires a fresh external output directory below
`/var/tmp/codex/ModSecurity-conector`, outside checkouts and without symlink
paths. The driver retains and actually uses `nginx-binary` and
`nginx-module.so` snapshots, bounded to 64 MiB each. Together with `nginx.conf`,
`stdout.log`, and `stderr.log`, these form the five-file digest-bound evidence
bundle; captures are limited to 64 KiB combined and execution to 10 seconds.
`source-result.json` and its single-record `source-result.jsonl` companion
carry the receipt and `artifacts.configtest_dir` for the official collector.
The selected driver dispatches each registered case into its own fresh
`configtests/<case_id>` child; canonical retention uses
`inventory/configtests/<case_id>`. A Boolean receipt cannot fulfill the size
case, and independently executed cases cannot overwrite one shared bundle.
Keep these local artifacts external; they are not upload or commit material.

Directory admission checks the exact external output parent and its ancestors,
and the selected driver's build, results and configuration parents, through
the existing non-following `ensure_safe_runtime_directory` contract. Owned
`0755` parents are permitted; group- or other-writable parents are rejected.
Each new case child is private `0700`; an existing case child is rejected
before result append. An existing result file must be owned by the effective
UID, regular, have exactly one hard link, have no `0022` permission bits and
be at most 4 MiB. An otherwise admissible `0644` result file remains allowed.
These checks retain external-root containment and checkout exclusion; they
do not add HTTP evidence or change the accepted configtest diagnostics.

The matching Framework contract validates configuration evidence rather than
inventing a native request event. This operation proves parsing/rejection
only: no HTTP request, daemon startup, listener, master/worker identity,
reload, or protocol coverage is claimed. Caller-provided source SHAs require
independent run-provenance binding; trusted build inputs remain a prerequisite.
The contracts are limited to `invalid_boolean` and `invalid_size`, not every
phase-0 catalog case,
and cannot establish full required coverage or exact-head E2E PASS.

### HAProxy hosted evidence projection

The fixed `with-crs/no-mrts` HAProxy runtime cell may upload evidence only
after its runtime has exited and its cleanup result has been checked. It does
not upload the runtime root, build root, cache root, process logs, or a copy of
any of those roots. Instead, a source receipt for the fixed HAProxy P2 case is
strictly parsed and compared with trusted workflow values, then newly
serialized into exactly `haproxy-runtime-evidence.json` and `manifest.json`.
Both files contain bounded allowlist metadata and SHA-256 digests only; they
contain no body, header value, cookie, token, credential, opaque handle,
absolute path, raw log, or free-form runtime error text.

Receipt bytes cross through a fixed unprivileged `head --bytes=16385` stream
cap, then to the evidence projector only through standard input after the
identity drop. The projector accepts at most 16 KiB and rejects the 16,385th
byte, so the workflow never buffers untrusted receipt output in a shell
variable. Receipt bytes are never command-line arguments to `sudo`, `unshare`,
or `setpriv`.

The projection and verifier reject unexpected names, paths, JSON keys, types,
special files, symlinks, size-limit violations, and digest mismatches. Their
staging package is created below a new root-owned `RUNNER_TEMP` child. The
package directory is owned by the separate evidence UID and grouped to the
upload reader's runtime GID: it starts as `0700`, then the projector seals it
at `0550`. The two fixed evidence-identity files remain `0444`, but an
unrelated identity cannot traverse the `0550` directory; effective pathname
read access is limited to the evidence owner and that upload-reader group.
The runtime/upload reader has read/traverse permission only, never directory
write, rename, unlink, or chmod permission. The verifier checks this ownership
and mode contract immediately before the pinned upload action. Checkout code
for runtime, source export, projection, verification, and the final workflow
summary executes only after a private PID/mount namespace and privilege drop
with `no_new_privs`; privileged operations have fixed staging-only paths and
do not execute checkout code.

Each embedded immutable-Git-object launcher verifies the exact Git blob
preimage `b"blob " + decimal length + b"\0" + source` before `compile` can
run it. Here `\0` is Git's single NUL delimiter, not a printable backslash and
zero; a mismatched preimage fails the job before any selected checkout code is
executed.

For an evidence-receipt runtime, cleanup first asks the `setsid` leader to
stop, gives it a bounded reaping window, then terminates any remaining process
group and escalates to `KILL` only if the bounded termination window expires.
It still waits for the recorded leader and verifies that its process group is
empty. Any failed stop, wait, or residual-group check prevents the receipt,
projection, and upload.

This boundary records only the fixed P2 receipt and does not claim P3/P4,
production readiness, or a successful hosted result until the exact workflow
run and its uploaded artifact have been observed.

## Status and promotion

| Status | Meaning |
| --- | --- |
| <code>PASS</code> | The selected check met its recorded conditions |
| <code>FAIL</code> | A required condition was not met |
| <code>BLOCKED</code> | A declared prerequisite was unavailable or unsafe |
| <code>NOT EXECUTED</code> | The case/path was deliberately not run |
| <code>NOT APPLICABLE</code> | The case/path is outside the documented scope of the selected job or profile |
| <code>UNSUPPORTED</code> | The selected host model cannot provide the required capability |

Promotion is evidence-gated. A build, configuration load, capability
manifest, generated report, or static inventory does not turn an unexecuted
case into PASS. Keep current readiness and run-specific status in the current
reports; this guide explains the model rather than preserving historical
status matrices.

CI control records may use the corresponding lowercase values `passed`,
`failed`, `blocked`, `not_executed`, and `not_applicable`. They preserve the
direct check result before a recursive orchestration layer can replace its
exit code; they are not runtime-evidence records. A `blocked` or
`not_applicable` control record permits workflow success only where that
specific workflow contract explicitly allows it.

## Historical context

Earlier per-connector proof-of-concept summaries, planning notes, and
intermediate evidence summaries were consolidated into the connector guides,
current reports, and architecture/evidence audit. They did not establish a
separate source of truth and remain available through Git history. The current
evidence boundary above is unchanged.

## Local development and safety

Use externally writable runtime, cache, build, log, and evidence roots selected
through documented variables. The repository does not prescribe a developer
checkout location. Missing optional components should use the declared blocked
or prerequisite exit behavior rather than silently downloading, installing, or
falling back to an unrelated system binary.

For variable format, defaults, setters, and security notes see
[Variables](reference/variables.md). For host/profile syntax see
[Configuration](configuration.md).

## Related references

- [Architecture](architecture.md)
- [Connector guides](connectors/README.md)
- [Operations and security](operations-and-security.md)
- [Current reports](../reports/README.md)

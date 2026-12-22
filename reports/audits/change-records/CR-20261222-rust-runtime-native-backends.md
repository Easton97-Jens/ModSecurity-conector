# Change Record: CR-20261222-rust-runtime-native-backends

**Language:** English | [Deutsch](CR-20261222-rust-runtime-native-backends.de.md)

Interim review record for the user-requested Draft PR targeting `rust`; the full Rust migration remains incomplete.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-rust-runtime-native-backends |
| Date (UTC) | 2026-12-22 |
| Base revision | `27fc0e59ffa14042a0fc8eac0930459797af3252` |

## Motivation and problem statement

Complete the shared Runtime response lifecycle and replace the unused companion-registry placeholders with ownership of live native transactions. Keep backend selection and final SDK linking explicit. This is one migration package, not acceptance of all ten host profiles.

## Acceptance criteria

Ordered P3/P4/EOS, monotonic commitment, distinct engine/host outcomes, bounded companion admission, single claim, expiry and exactly-once cleanup must be observable. Native and mock builds must be separate. Real-engine Allow/P1–P4 decisions must match the retained C reference. Required workspace/host checks remain independent criteria.

## Implementation decision and rationale

Use the existing generic Core Runtime and NativeOps. Move claimed transactions into RAII sessions; keep capacity reserved through native cleanup outside the mutex. MRC1 and HTTP authorization use those live leases and shared safe deadline I/O. Preserve raw URI/Host/version bytes through parser, mapper, contract, events and FFI. Bound loopback listener admission and keep reply ownership until a complete write. Use OS randomness, zeroize and subtle. Forward SDK paths as Cargo metadata and link final artifacts. Retain legacy references for host parity.

## Changed files

Core runtime/response/registry, raw metadata views, HTTP parser/TCP/listener and shared socket I/O; NativeOps and native integration tests; FFI backend/build metadata and erased temporary C strings; shared connector build support; Rust test runner; MSRV pin/lockfile; Envoy reply ownership and narrow Clippy fixes; paired architecture/connector/ADR documentation. Framework workspace recognition is a separate repository change. MRTS and the Parent gitlink are unchanged. Local C-finding and mapping files are ignored.

## Commands executed

Run root: `/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222`; exact commands/environment/exits are in validation.jsonl and numbered logs. Full make test-rust passed build, five final service linkage checks, 585 tests (0 failed/ignored) and warning-denied docs, then failed Apache/NGINX scaffold Clippy (135, exit 2). All eight service/Core/FFI crates passed strict all-target Clippy on Stable and Rust 1.90 (133/134). Nine native Runtime/MRC1/HTTP tests passed (136). Direct C/Rust comparison: five equal Runtime cases (137), plus 290 equal HTTP head/metadata cases (139). Separate mock gates passed (140). Current cargo-audit with deny warnings found no known vulnerabilities or warnings (138). Broad response/registry mutation retains 39 misses (047); cleanup caught 10/10 (078). Deadline mutation with all Core tests had 9 caught, 1 unviable, 1 timeout (127); deterministic clock/poll tests caught all 10 viable mutations, 1 unviable (132). No full migration or host acceptance is inferred.

## Security impact

Core forbids its own unsafe code. Preserve the FFI RwLock and native version refusal; do not make unsupported Send/Sync claims. The current user explicitly requests upload of the entire Rust code/documentation snapshot. C findings remain exclusively in the ignored local file; no raw findings or sensitive logs are included.

## Runtime evidence

The SDK is the SHA-256-checked libModSecurity 3.0.18 release. Native library tests cover real rule decisions and cleanup. The C reference is `f6804b6f6ac5c472fcde09735faa4cbafbc8a87d`; its runtime C file is byte-identical to this branch's retained runtime. Compared outputs include decision, status, rule ID, body counters and final cleanup. No fresh native host acceptance is claimed.

## Known limitations

Full MRC1 differential/error qualification and service adoption, HTTP controller/CLI/private-binding implementation, bounded workers, complete native host ABIs, Traefik Go replacement, Framework/CI adaptation and all-profile acceptance remain open. HTTP parsing, TCP processing and listener admission are implemented components, not a finished server. Byte parity of additional fields/protocols still needs review. The base already removed Common C headers/sources; the exact reference is retained externally.

## Remaining risks

Existing native host scaffolds and LoadedEngine Send/Sync assertions still need review. A library test, ELF runtime path or compiled DSO cannot establish native module loading, all protocol modes, late host actions or production readiness.

## Checks not run and rationale

All-profile host/protocol/differential, fuzz, load, sanitizer, release and GitHub current-head qualification remain incomplete. Mutation runs are recorded with their misses and limited scope. Local Sonar was waived by the current user; CI gates remain enabled. The current Change Record archive check passed (156). Bilingual checks still fail on two inherited root documents lacking German companions (153), and the earlier link check failed on an inherited connectors/README.de.md report-directory link (150). That link was corrected in both languages and the link check passed (176). The two inherited companion gaps remain open; the Draft PR is not fully qualified.

## Final diff and review status

Snapshot prepared in the isolated worktree on `codex/rust-migration-20261222` for a Draft PR targeting `rust`. No merge is authorized. The selected public rewrite base diverges from `rust`, including older removals; base reconciliation and full acceptance remain required before integration. Parent and Framework are delivered separately without changing the Parent gitlink. The local execution plan tracks every outstanding full-migration requirement.

The user requested the latest official GitHub engine. The follow-up pins SDK
3.0.19 and archive SHA-256
`4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81`.
Unmodified upstream configure/build/install passed (160). The wrapper reports
3.0.19 at runtime; 39 declared FFI symbols are exported. Thirty FFI/Runtime tests
passed (162); five direct C/Rust cases with the same SDK matched (164). Full make
again passed 585 tests, final loader checks, build/fmt/docs, but remains exit 2
for existing Apache/NGINX scaffolds (163). All eight service/Core/FFI crates passed
strict Clippy with this SDK on Stable and Rust 1.90 (169/170). CI's pinned engine
and push triggers now cover the requested Rust work; no gate or permission was
weakened. The API minimum 3.0.18 is distinct from the validation SDK 3.0.19.

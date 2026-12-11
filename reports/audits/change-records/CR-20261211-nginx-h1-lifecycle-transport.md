# Change Record

**Language:** English | [Deutsch](CR-20261211-nginx-h1-lifecycle-transport.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-nginx-h1-lifecycle-transport |
| Date (UTC) | 2026-12-11 |
| Base revision | `931d778a` |


## Motivation and problem statement

An interrupted native request-body read lacked a phase-specific transport observation and engine ingestion before cancellation. Small complete local responses also needed a P4 decision before original headers were committed.

## Acceptance criteria

Observe actual decoded body ingestion before interruption, record the host cancellation cause and release the native transaction once. A complete first local response chain must permit a real pre-commit deny. Streaming must still deliver its first byte before origin EOS.

## Implementation decision and rationale

During a native main-request body read, supply decoded bytes to libModSecurity before NGINX retains the body. Evaluate the rule when the body completes. Record an observed host request-body disconnect or timeout at P2 and use the existing cancellation contract. A body read by another native owner uses the retained-body path.

For small local responses already complete in the first main-request body chain, evaluate P4 in Safe or Strict mode before committing output. A deny uses the existing native error finalization. Incomplete first chains release the pending headers and continue streaming.

## Changed files

The NGINX access, body, header and log paths, module initialization and shared request context implement these boundaries. The English and German connector documentation describes their scope.

## Commands executed

NGINX 1.31.8 built with the pinned libModSecurity 3.0.17. Native local request-body, P4 and streaming diagnostic drivers exercised the resulting development builds.

## Security impact

The existing engine intervention and cancellation contracts remain the enforcement authority. Actual native events record body counts and the host cause. The bounded pre-commit path requires a known positive Content-Length of at most 64 KiB and a complete first main-request chain.

## Runtime evidence

Local development runs use NGINX 1.31.8 and libModSecurity 3.0.17. Partial body runs observed eight bytes appended before each client action, one cancellation and one release. The idle timeout recorded host 408 with an empty client wire capture. The two-chunk rule matched after the second append and returned a complete 403. The local P4 controls returned 403 with rule 1100301, unsent original headers and no original marker. A proxied streaming control delivered its first byte before origin EOS.

All 129 selected cases passed the private H1 run on Parent `7629a75f` and Framework `2ddb282d`. The independent canonical evidence and transport hardening validators both completed successfully.

## Known limitations

The pinned libModSecurity 3.0.17 engine reports a Phase 1 drop as a deny. The corresponding drop and abort cases require a distinct native engine outcome. Official pinned H1 acceptance follows integration of this Parent revision.

## Remaining risks

Additional retained-body owners, file-backed bodies, asynchronous output and response boundaries require the applicable regression checks. Current-head CI and canonical evidence determine integration readiness.

## Checks not run and rationale

The full lifecycle matrix on the final integrated Parent and Framework revisions remains pending. The recorded local runs establish the observed development paths.

## Final diff and review status

Parent PR #520 is open for current-head CI and review. It contains the connector changes and paired documentation. The Framework gitlink is delivered through the separate submodule update workflow.

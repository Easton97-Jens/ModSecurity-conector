# Change Record

**Language:** English | [Deutsch](CR-20261211-nginx-h1-lifecycle-transport.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-nginx-h1-lifecycle-transport |
| UTC | 2026-12-11 |
| Parent base | `931d778a` |

## Change

During a native main-request body read, supply decoded bytes to libModSecurity before NGINX retains the body. Evaluate the rule when the body completes. Record an observed host request-body disconnect or timeout at P2 and use the existing cancellation contract. A body read by another native owner uses the retained-body path.

For small local responses already complete in the first main-request body chain, evaluate P4 in Safe or Strict mode before committing output. A deny uses the existing native error finalization. Incomplete first chains release the pending headers and continue streaming.

## Evidence

Local development runs use NGINX 1.31.8 and libModSecurity 3.0.17. Partial body runs observed eight bytes appended before each client action, one cancellation and one release. The idle timeout recorded host 408 with an empty client wire capture. The two-chunk rule matched after the second append and returned a complete 403. The local P4 controls returned 403 with rule 1100301, unsent original headers and no original marker. A proxied streaming control delivered its first byte before origin EOS.

The native Framework receipts and official pinned lifecycle result require their own integration and validation. The pinned engine executes Phase 1 drop as a deny.

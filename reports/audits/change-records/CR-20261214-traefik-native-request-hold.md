# Change Record: CR-20261214-traefik-native-request-hold

**Language:** English | [Deutsch](CR-20261214-traefik-native-request-hold.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-traefik-native-request-hold |
| Date (UTC) | 2026-12-14 |
| Base revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation and problem statement

Default request streaming is retained. The candidate mode adds a pre-upstream verdict gate.

## Acceptance criteria

With synthetic input, a P2 deny prevents handler entry; P3 deny suppresses application headers/body; P4 writes its first chunk before EOF.

## Implementation decision and rationale

`requestHoldDirectory` opts into a private file spool and replays only after the inspecting reader reaches EOF. Eight concurrent hold slots are available per middleware instance.

The request-hold regression lives in the pinned Framework’s Traefik Go overlay. The unbound duplicate in the Parent was removed; the three selected cases remain enabled.

## Changed files

- `connectors/traefik/native_middleware/README.md`
- `connectors/traefik/native_middleware/README.de.md`
- `connectors/traefik/native_middleware/middleware.go`
- this EN/DE Change Record pair

## Commands executed

The Framework-owned request-hold specialist runs the three cases under Go 1.26.9 with race detection. The canonical inventory and archive check passed with the duplicate removed.

## Security impact

Read, inspection, capacity and spool errors do not fall back to forwarding. The operator owns the private directory and its storage quota.

## Runtime evidence

Go handler, recorder and injected engine only. No live Traefik or real ModSecurity result.

## Known limitations

UDS does not attest effective rules or distinguish ProcessPartial from a complete allow. Blocking with body access and Reject is mandatory for the intended contract. No CONNECT or protocol upgrades in this mode.

## Remaining risks

Review effective native service rules, Yaegi loading and an H1 upstream/client observation before any production decision. Protect the spool volume and clean up after crashes.

## Checks not run and rationale

This correction did not run the live hosts, the full Framework matrix, or Sonar locally.

## Final diff and review status

Draft for review only. No changes to the common engine, Framework pin, or generated readiness evidence.

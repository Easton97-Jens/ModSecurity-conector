# Change Record: CR-20261214-common-phase-release

**Language:** English | [Deutsch](CR-20261214-common-phase-release.de.md)

## Scope and implementation

Adds an optional, connector-neutral release gate for an ordered blocking
profile. The upstream boundary requires final P1 and P2 approval. The
downstream response boundary also requires final P3 approval. P4 does not
gate response release; inspection and late actions stay with the host.
Unexpected ordering and failed verdicts stop the gate. This opt-in helper
does not change existing adapters, policy defaults, transport, or buffering.

Adapters may only record a final allow after complete inspection; a partially
inspected request is not approved by this profile. A caller must enforce
`WAIT`/ `STOP` at its actual host I/O boundary, not just write an evidence
record. The helper is not proof that any host currently does so.

## Files and validation

The Common header, a focused C unit test, the Common unit test inventory, and
this bilingual Change Record are changed. The new test passed GCC C17 and
C2X, C++17, and ASan/UBSan with leak detection disabled in the sandbox.
The unit runner passed shell syntax validation. The full linked Common suite,
host matrix, exact-head CI and SonarCloud were not run locally. No runtime
evidence was generated or promoted.

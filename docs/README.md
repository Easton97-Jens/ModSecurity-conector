# Documentation

**Language:** English | [Deutsch](README.de.md)

The repository is a Rust workspace. Fully ported Common C files were removed
(last complete C revision `f6804b6f`); `common/` keeps the units that are not
fully ported yet, and `connectors/` keeps the former C/Go host connectors, both
as templates for the Rust rewrite.

## Find documentation by task

| Task | Guide |
| --- | --- |
| Understand the crates and the engine binding | [Architecture](architecture.md) |
| Build and test the workspace | [Testing and evidence](testing-and-evidence.md), [build guide](build/README.md), [version pins](reference/version-pins.md) |
| Follow the shared P1–P4 lifecycle contract | [ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md) and the [decision index](decisions/README.md) |
| Work on CI or analysis | [CI entry points](../ci/README.md) and [security tooling](security/ci-security-tooling.md) |
| Upgrade a reviewed dependency | [Reviewed version upgrades](reviewed-version-upgrades.md) |
| Trace a change or external source | [Change traceability](change-traceability.md) and [origin and license references](../licenses/README.md) |
| Look up a term | [Glossary](reference/glossary.md) |
| Report a vulnerability | [Security policy](../SECURITY.md) |

## Documentation ownership

Maintain English and German companions together. Rust API documentation lives
in the crates (`cargo doc`); every ported item names its C origin there.
The legacy C/Go guides and examples are reference inputs, not evidence that a
Rust host route has passed its full profile acceptance.

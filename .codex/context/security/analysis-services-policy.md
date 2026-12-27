# External Analysis Services Policy

## Principle

External security/quality services are analysis inputs, not automatic truth. Use only currently configured, authorized, and technically verified access paths. Authentication, tool availability, or a successful upload is not itself a security/quality result.

This file owns **assessment composition** across external analysis services.

## OpenAI security analysis / TAC

When the current assessment explicitly requires the configured OpenAI security-analysis capability, resolve the actual active access path from current local control information and official current product guidance. Do not invent a local TAC daemon, CLI command, endpoint, model name, job API, or result identifier.

Record the actual selected scope/revision, files or bounded context analyzed, invocation/interface actually used, returned candidate findings, available run/request/session identifiers, and limitations. Validate candidates against current source and local evidence.

Do not send secrets, `.codex` credentials, unrelated private data, raw customer payloads, or a broader repository scope than required.

## Reconciliation

Keep OpenAI/TAC candidates, repository tests, compiler/static-analysis results, and runtime evidence as distinct sources.

Deduplicate by root cause only after preserving provenance, revision, location, and validation evidence. A missing scanner/AI finding does not disprove a locally demonstrated issue. A successful external analysis does not substitute for builds, tests, runtime evidence, or another required analysis source.

Where two services disagree, record the disagreement and validate the underlying code/control path rather than selecting the more favorable result.

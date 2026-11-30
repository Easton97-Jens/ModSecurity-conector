# Change Record: CR-20261124-essential-docs-and-examples

**Language:** English | [Deutsch](CR-20261124-essential-docs-and-examples.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261124-essential-docs-and-examples |
| Date (UTC) | 2026-11-24 |
| Base revision | `48c4672dc07458411288570515bb8357f1e9e581` |

## Motivation and problem statement

Repeated onboarding, mode explanations and validation caveats made it hard to find the host-specific choices and commands. Old PR and analysis records appeared alongside the current guides.

## Acceptance criteria

Readers can choose any of the ten profiles, reach its configuration layouts and validation instructions, and find current prerequisites in both languages. Historical records remain reachable. Example directives and generated references match the host configuration contracts. No `pr-*` paths remain in `docs/` or `examples/`.

## Implementation decision and rationale

Use the documentation and example indexes as navigation, keep setup in the getting-started guide and leave host-specific prerequisites with the matching examples. Move the response-limit checklist and two PR #421 SonarQube records into the audit archive, with short pointers at their former paths. Select the checked-in Envoy template explicitly and remove an obsolete NGINX comment about native event logging. Remove the eight `pr-*` documentation pairs and keep the remaining historical citations bound to their original content at the base revision. After merging Parent master `0c8252d118b40afe680eab7f5cc88913568b8ba7` into the PR branch, align Envoy, lighttpd and Traefik examples with the current admission and host-action contracts.

## Changed files

- `docs/README{,.de}.md` and `docs/getting-started{,.de}.md`
- `examples/README{,.de}.md` and the six host README pairs under `examples/`
- `examples/nginx/safe/nginx.conf` comments
- `docs/response-limit-stack-checklist{,.de}.md` and `docs/sonarqube-pr421-{closeout,triage}{,.de}.md`, with their content under `reports/audits/documentation-history/`
- Sixteen `pr-*` files in `docs/` removed. Links in the testing, body inspection, Phase-4 and SonarQube guides and in the affected audit records now point to the pinned historical files.
- Strict admission comments in `examples/envoy/ext-authz/{strict,all}/` and explicit middleware modes in `examples/traefik/native-uds/{off,safe,strict,all}/traefik-dynamic.yaml` and `examples/traefik/off/traefik-dynamic.yaml`.
- This Change Record pair

## Commands executed

- `make check-bilingual-docs`, `make check-doc-links` and `make check-variable-documentation` passed on the edited guides with the pinned Framework checkout and Python `3.15.2`.
- `git diff --check` passed. A focused comparison confirmed identical ten-profile layout links and active NGINX directives relative to the base revision.
- The Envoy README snippet ran with a temporary `BUILD_ROOT`. It generated local TLS files and rendered the selected template as parseable YAML.
- `make check-no-crs-doc-consistency` reproduced the PR lint failure and passed after the overview restored the six host names, `capabilities.json`, and the scope of `minimal_runtime_smoke`.

- After the master update, `make check-no-crs-doc-consistency`, `make check-bilingual-docs`, `make check-doc-links` and `make check-variable-documentation` passed with Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`. The native example matrix checked ten profiles and 30 variants. Focused checks verified Envoy directives, Patched lighttpd streaming and matching plugin/engine policies in six Traefik configurations.

## Security impact

The change affects documentation and example configuration. Explicit Traefik middleware modes keep the examples aligned with their engine policies after the middleware default changed to `off`. Existing host, private socket, certificate, logging and policy boundaries remain specified in the relevant guides. The temporary TLS files were used only for configuration preparation.

## Runtime evidence

Configuration materialization was verified for the Envoy example. This establishes template rendering and YAML parsing only.

## Known limitations

The repository link check covers checked-in relative links. External destinations and historical runtime statements retain their original scope.

## Remaining risks

Links from outside the repository to archived sections may need the corresponding archive URL.

## Checks not run and rationale

No connector hosts or lifecycle campaigns were started for these editorial changes. The Framework example module is archived and the standard test admission rejected the invocation. The focused comparison and materialization checks above cover the changed example material.

## Final diff and review status

The scoped review covers English and German guides, archived records, their pointers, the `pr-*` removals and link repairs, and updated example policies and admission notes. Publication and CI are tracked on the pull request.

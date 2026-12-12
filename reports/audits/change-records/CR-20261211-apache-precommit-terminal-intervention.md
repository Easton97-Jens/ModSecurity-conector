# Change Record: CR-20261211-apache-precommit-terminal-intervention

**Language:** English | [Deutsch](CR-20261211-apache-precommit-terminal-intervention.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-apache-precommit-terminal-intervention |
| Date (UTC) | 2026-12-11 |
| Base revision | `5e9d8589cc3d306d2bd041908ea66157f70e45d0` |

## Motivation and problem statement

An Apache output-filter invocation can contain the final response data and EOS before any response has been committed. Releasing that data before the final Phase 4 decision turns a possible precommit intervention into a late decision. A truly empty producer callback used to establish Phase 3 must also avoid creating a downstream response boundary before the terminal decision. These cases are relevant to the outstanding H2 ErrorDocument regression.

## Acceptance criteria

Evaluate Phase 4 before releasing a terminal brigade when the response is uncommitted. Consume a truly empty Phase 3 callback without passing it downstream. Preserve progressive delivery, first-byte behavior and the existing Safe/Strict actions for responses that have already committed. Complete the prescribed Apache suites, H1, H2, all four supplemental groups, the independent final audit and the H2 ErrorDocument regression with their original criteria. Delivery requires completed analyses for the actual PR heads with zero new SonarQube Cloud Issues and a passing Quality Gate, followed by verification of the integrated master revisions and cleanup.

## Implementation decision and rationale

After preparing and normalizing the current brigade, `output_filter` returns `APR_SUCCESS` for a genuinely empty brigade. A nonterminal brigade is released immediately. If EOS is present and `apache_phase4_response_committed` is false, the filter calls `apache_output_filter_finish_response` on the entire current brigade before forwarding data. The committed terminal path retains its existing split, release and finalization sequence. This decision uses the brigade already available in the current call; it does not retain response data across output-filter calls.

The Apache English/German README pair describes this terminal-brigade behavior. The Apache capability descriptions distinguish the current precommit EOS brigade from the terminal fragment after commitment without changing capability states or evidence requirements. The configuration reference pair and configuration inventory were regenerated through their source generator. The dependent Framework change supplies the named precommit producer route and preserves the progressive producer controls and the existing ErrorDocument assertions.

## Changed files

`connectors/apache/src/msc_filters.c`, `connectors/apache/capabilities.json`, `examples/apache/README.md`, `examples/apache/README.de.md`, `examples/apache/configuration-reference.md`, `examples/apache/configuration-reference.de.md`, `reports/connector-configuration-inventory.json`, and this English/German Change Record pair. Framework delivery and the dedicated Parent submodule-update PR retain their own repository and delivery boundaries.

## Commands executed

The coordinator observed successful completion of the following Parent commands against the task working trees:

- `make check-active-inventory`
- `make check-connector-config-reference`
- `make check-bilingual-docs`
- `make check-apache-common-adoption`
- `make check-apache-c-standard-wiring`
- `make check-apache-c-standards`
- `make check-apache-intervention-cleanup`
- `make check-apache-native-response-limit`
- `make check-apache-event-sink`
- `make check-apache-request-transaction-cleanup`
- `make check-apache-ruleset-cleanup`

On-demand checks used `ON_DEMAND_TESTS=1`. These results qualify the checked layers of the current task working trees; they do not establish host acceptance or a final committed revision. The current candidates are Parent `2547a4f5` and Framework `de557e2a`; their logs are under `/var/tmp/codex/ModSecurity-conector/runs/apache-closeout-20261211/candidate-de557/logs/`. Later changes require matching evidence.

## Security impact

The changed boundary is the release of response bytes relative to a disruptive Phase 4 decision. A decision reached before commit must be able to prevent release of the current terminal brigade. Progressive responses remain subject to the existing measured postcommit policy. Secrets checks and the CI SonarQube Cloud analysis are separate requirements; neither a successful static check nor source inspection establishes response confidentiality on the host.

## Runtime evidence

For candidate Parent `2547a4f5` / Framework `de557e2a`, native `make build-apache`, configuration load, start, and all 54 Apache smoke cases passed. The 15 registered H2 wire cases passed with their original bundle validators. The original `rogue-error-document-h2` runner passed: HTTP/2 403 on stream 1 with rule `2190401`, followed by HTTP/2 200 on stream 3 of the same connection. Its H1 counterpart also passed with 403 and rule `2190401`. The current H1 configuration group passed 5/5, the five H1 current-response modes passed, and the original H1 SDK append-error oracle passed with a task-local module built from the candidate sources. The current Apache Autotools bootstrap check passed. Evidence resides below `candidate-de557/` in the external task run root. Full H1 lifecycle, the H2 SDK error group, complete Parent/Framework suites, independent audit, exact-head PR gates and integrated-master acceptance remain open. Historical results are not promoted to this candidate.

## Known limitations

These candidate host results establish the observed HTTP/2 response denial and same-connection follow-up on the tested pair. They do not establish the complete 21-case H1 lifecycle, the H2 SDK append-error group, or acceptance of a later PR head and integrated master. Those claims require their original validators and matching revision-bound evidence.

## Remaining risks

The Apache change and Framework fixture dependency must be delivered in dependency order. A later source, Framework pin or master revision change requires matching evidence. The known ErrorDocument regression passes on the current candidate; its final-head and integrated-master checks remain completion gates.

## Checks not run and rationale

Validation continues. The complete H1 lifecycle, H2 SDK error group, full prescribed suites, independent final audit, final PR CI and SonarQube Cloud checks, and integrated-master acceptance have no terminal successful result recorded in this revision of the Change Record. This same record will be updated as those required results arrive.

## Final diff and review status

This record describes the current Parent candidate and its observed checks. Final diff review, completed CI and Cloud checks, integration and restoration are pending in the active execution plan; no successful master integration is claimed here.

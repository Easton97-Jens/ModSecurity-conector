# Reports

**Language:** English | [Deutsch](README.de.md)

Reports are organized by current evidence role. They do not replace the
run-local artifacts from which a claim was validated.

| Area | Canonical source | Purpose |
| --- | --- | --- |
| Current core evidence | [current/core-completion.md](current/core-completion.md) | Bounded selected six-connector HTTP/1.1 core evidence. |
| Current readiness | [current/readiness.md](current/readiness.md) | Current status, boundaries, and deliberately unmade claims. |
| Architecture and evidence audit | [audits/architecture-and-evidence.md](audits/architecture-and-evidence.md) | Consolidated architecture, runtime-root, transport, and evidence contract. |
| Change Records | [audits/change-records/README.md](audits/change-records/README.md) | Versioned, manually maintained records for non-trivial changes. |
| Configuration inventory | [connector-configuration-inventory.json](connector-configuration-inventory.json) | Generated source-backed connector, Common Runtime, and engine option inventory. |
| Historical testing reports | [testing/ARCHIVE.md](testing/ARCHIVE.md) | Archived outputs with their recorded source revisions. |

The previous files under `testing/generated/` are linked as historical reports. The archived versions describe their recorded source revisions.

Generated test-matrix and runtime reports are not committed. The repository
changes faster than a generated snapshot stays current. A local generator run
still writes `testing/generated/`, `testing/test-coverage-overview*.md` and
`testing/runtime-validation-snapshot.json`; `.gitignore` keeps these outputs
out of commits. The Framework check `check-connector-test-matrix.py` renders
them in a private clone to prove that generation still works.

Regenerate the configuration inventory and its paired example references with
`make generate-connector-config-reference`; verify source/documentation parity
with `make check-connector-config-reference`.

<a id="historical-i12-evidence"></a>

## Historical artifacts

The historical run artifacts and reports are available in their original Git revision.

- [Apache I12 rule-equivalence probe](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/apache-i12-20261015/rule-equivalence-probe.py)
- [lighttpd I12 snapshots](https://github.com/Easton97-Jens/ModSecurity-conector/tree/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/lighttpd-i12-20261015)
- [Master reconciliation of 2026-11-02](https://github.com/Easton97-Jens/ModSecurity-conector/tree/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/master-reconcile-20261102)
- [Sonar follow-up of 2026-10-28](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/sonar-connectors-followup-20261028.json)
- [Sonar Cloud triage of 2026-10-28](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/sonarqube-cloud-20261028-triage.json)
- [I09 command evidence](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/i09-native-route-command-evidence.md)

A clone containing the archive revision can retrieve an original file with `git show <revision>:<repository-relative-path>`.

## Historical audit inputs

The Apache I12 case ledger, final review and rule-equivalence probe, and the finding intake file document historical cases. Active Framework checks read these files at their existing paths.

## Portable path notation

Committed reports never rely on a particular workstation's directory layout.
When a retained record needs to name a runtime location, it uses one of these
display-only references; the run ID, hashes, and repository-relative artifact
names remain the provenance contract.

| Reference | Meaning |
| --- | --- |
| `<repository-root>` | The checkout containing this report. |
| `<verified-run-root>` | The configured root of a verified runtime run; it contains `build/`, logs, and the component cache for that run. |
| `BUILD_ROOT:<relative-path>` | A path below the configured `BUILD_ROOT` environment variable. |
| `<historical-run-root:run-id>` | A retained historical workspace identified by `run-id`; it is not a path readers should recreate. |
| `<local-state-root>` | Non-contract, developer-local state retained only in historical evidence descriptions. |
| `<temporary-work-root>` | Disposable temporary workspace used during a command or comparison. |
| `<local-home-root>` | A home-directory-relative location whose concrete user or host path is intentionally omitted. |
| `<external-source-root>` | An externally supplied source checkout, never a required location in this repository. |

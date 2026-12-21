# SonarQube Cloud analysis

**Language:** English | [Deutsch](sonarqube-analysis.de.md)

## Current local Sonar Free procedure (2026-11-07)

Use the existing `sonar` / `/usr/local/bin/sonar-with-env` SSH starter. Project
files, Codex and Git stay on the local workstation; the native CLI and Secrets
scanner run on the separate Sonar host that the starter reaches over SSH. Its
address is local host configuration and is not recorded here. Do not install a local native CLI or change global
hooks, trust, credentials, SSH keys or subscriptions. Sonar MCP remains disabled.
The repository's local operational authority is
[the Sonar Free policy](../.codex/context/sonarqube-policy.md).

Before reading a file or searching its contents, explicitly scan that file or
its exact selected bytes with `analyze secrets`. Filename-only discovery may
precede the scan. Suppress raw scanner output, inspect the actual exit status,
and continue only on completed exit 0. Findings, scanner errors, unavailable
scans and incomplete results stop further file reads and changes until resolved;
never print raw findings or credential values. Recheck changed bytes before
reading them again. For example, the shell must finish this command with exit 0
before the selected file is read:

```sh
rtk bypass /usr/local/bin/sonar-with-env analyze secrets --stdin < path/to/file > /dev/null 2>&1
```

The installed global `UserPromptSubmit` and `PostToolUse/apply_patch` Sonar hooks
perform deterministic Secrets checks only; the latter selects actually edited
files. These hooks and their scanner children use the direct starter **without
RTK**. Interactive and agent-issued shell commands retain RTK, as shown here;
the existing independent RTK `PreToolUse/Bash` hook remains effective. Do not
copy the global Sonar registrations into project configuration. Existing Git
Secrets checks remain effective.

A clean Secrets check permits continued development without a successful Vortex,
STANDARD or DEEP run. Do not automatically invoke aggregate `sonar analyze`,
Vortex/agentic analysis, paid remediation or Advanced-Security/SCA. Only available
Free functions belong to this local procedure.

Resolve each repository's own key from `.sonar-config.json`
(`project.projectKey`) or `sonar-project.properties` (`sonar.projectKey`), after
scanning the selected binding file. Both bindings must agree if both exist.
Missing or ambiguous binding requires asking for the key before project-specific
queries; standalone Secrets scans remain possible. Never use a global default,
a sibling repository's key or an advisory/native target key. The current Parent
binding is `Easton97-Jens_ModSecurity-conector`; pass it explicitly:

```sh
rtk bypass /usr/local/bin/sonar-with-env remote project
rtk bypass /usr/local/bin/sonar-with-env list projects
rtk bypass /usr/local/bin/sonar-with-env list issues -p Easton97-Jens_ModSecurity-conector
rtk bypass /usr/local/bin/sonar-with-env quality-gate status -p Easton97-Jens_ModSecurity-conector
```

Available Free reads include project inventory, issues, Quality Gate, metrics,
coverage and duplication. For the latter three, use supported read-only `api
get` operations with the same explicit key in the API's project parameter;
consult the starter's current help and advertised capabilities before selecting
an endpoint and parameters. Help or capability output alone proves neither
successful scanning nor authentication.

Cloud results describe the **last analyzed Cloud revision**, not unchecked local
changes. A local Secrets pass proves only the scanned content's Secrets result;
it is no complete code-quality analysis. Preserve existing CI SonarScanner
analyses, their source scope and independent projects, supported analyzer modes,
CI-managed authentication and gate waits within Free-plan limits. CI keeps its
own execution context. Independently applicable PR Quality Gates still require
a terminal passing result for the **current PR head SHA**; stale, pending,
failed or inaccessible results are not a pass. Do not weaken gates, tests,
coverage thresholds, rules or exclusions to obtain one.

The supplied 2026-11-07 installation acceptance records scanner-child exit 0 for
the prompt and apply-patch checks, while the hook-handler process exits are
unknown. This is prior evidence, not fresh automatic-event acceptance for this
checkout or session. Manual scanner or handler invocations cannot establish a
new automatic event; that requires current event/session evidence.

## Analysis of the Rust workspace

The `sonarqube.yml` workflow, its source scope in
[`sonar-project.properties`](../sonar-project.properties) and the Quality Gate
wait remain in place. The scan itself runs through the pinned Framework action
`sonar-private`, whose analysis profiles still target the former C/C++ tree.
Analysis of the Rust crates and the removal of the C/C++ profiles need a
Framework update; until then the Sonar result does not describe the Rust code.

## Historical record

The revision-bound analysis records of the C/C++ era (native target projects,
compilation-database workflow, the PR #382 and PR #421 closures) remain in the
Git history of this file at revision `f6804b6f`. They describe those revisions
only.

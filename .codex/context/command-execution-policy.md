# Command Execution Policy

## Purpose and ownership

Execute authorized repository-native commands directly. Prefer current Make targets
and checked-in scripts. This file owns local command invocation; it grants no
repository writes, network access, package installation, service changes, Git
delivery, merge authority, authentication or other material action.

## Authorization

The owning domain policy remains authoritative for each action. Direct command
execution never grants permission to:

- install or update packages;
- change system services or global configuration;
- write outside the current task/repository/storage authority;
- perform a Git write that the Git policy does not allow;
- commit, push, create/update a PR, merge, release or deploy without authority;
- bypass Framework or MRTS repository boundaries;
- expose or inject credentials;
- weaken tests, scanners, warnings, branch protection or quality gates.

## Tool-specific authentication and isolation

Keep independently required authentication, sandbox and provenance launchers.
Their owning policies still apply. For SonarQube, authentication and execution
remain owned by `sonarqube-policy.md` and the existing
`/usr/local/bin/sonar-with-env` starter. Do not copy global hook registrations into
project configuration or alter unrelated hooks, trust or credentials.

Command execution and tool authentication are separate boundaries; neither
substitutes for the other. Non-shell plugin/API actions retain their own interface
and authorization rules.

## Environment and secret handling

Follow the active shell-environment and security policies. Do not dump inherited
environments or discover secrets. Never put credentials in command arguments,
logs, evidence, configuration or task plans. Record only the minimum context
needed to reproduce an authorized action.

## Failure and evidence

Diagnose unavailable commands and report missing prerequisites under the feasibility
policy. Preserve complete output for machine-readable results and evidence. Record
the actual command, working directory, relevant scope, exit status and limitations.
Preserve historical command records as executed; do not relabel old runs as new
native-command execution.

# Command Execution Policy

Execute authorized repository-native commands directly. Prefer current Make targets
and checked-in scripts. Preserve full output for machine-readable results and evidence.

## Authorization

Command execution never grants permission to:

- install or update packages;
- change system services or global configuration;
- write outside the current task/repository/storage authority;
- perform a Git write that the Git policy does not allow;
- commit, push, create/update a PR, merge, release, or deploy without the corresponding authority;
- bypass Framework or MRTS repository boundaries;
- expose or inject credentials;
- weaken tests, scanners, warnings, branch protection, or quality gates.

The owning domain policy remains authoritative for the action itself.

## Tool-specific wrappers

When another mandatory wrapper also applies, **both boundaries remain active**.

This applies to any task-specific authentication, sandbox, or provenance wrapper: command execution and tool authentication are separate controls and neither substitutes for the other.

## Environment and secret handling

Command execution does not permit environment dumping or secret discovery. Follow the active shell-environment and security policies.

Do not place secret values in:

- command arguments;
- logs or evidence records;
- wrapper configuration;
- task plans;
- reports.

Record only the minimum command/evidence needed to reproduce or explain the action.

## Failure and evidence

Diagnose unavailable commands and report missing prerequisites under the feasibility
policy. Record the actual command, working directory, exit status, and limitations.
Preserve historical command records as executed.

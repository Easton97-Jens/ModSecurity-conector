# Command Execution Policy

## Purpose and ownership

This file owns local shell-command execution in the Parent control plane.
Execute repository-native commands directly, preserving complete output when required for evidence.
Use the current Makefile, component build files and checked-in scripts as command sources of truth.

## Authority and independent controls

Command invocation grants no additional authorization. Preserve repository boundaries, sandbox checks, approvals, authentication, secret scanning and Git delivery rules. Do not install packages, change services, mutate credentials, weaken checks or deliver changes without the corresponding task authority.

For SonarQube use the canonical `/usr/local/bin/sonar-with-env` launcher under `sonarqube-policy.md`. Other task-specific authentication, sandbox and provenance wrappers remain mandatory.

## Environment and evidence

Never dump secret-bearing environments or put secrets in arguments, logs, configuration, plans or reports. Record the actual command, working directory, scope, exit status and limitations when evidence is required. Preserve historical command records as executed. If a required tool is unavailable, report the concrete blocker and continue only independent work.

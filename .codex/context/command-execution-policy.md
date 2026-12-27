# Command Execution Policy

Use repository-native commands directly through the shell. Prefer current Make targets and checked-in scripts; discover their supported interfaces before use.

For machine-readable output and evidence, preserve complete command output. Record the command, working directory, scope, exit status, and limitations when evidence is required.

Command execution does not authorize package installation, service changes, credential access, writes outside the task, Git delivery, merge, or changes across repository boundaries. The owning domain policy remains authoritative.

Do not dump environments or credentials. Keep secrets out of arguments, logs, plans, configuration, and reports. Preserve unrelated hooks and security checks.

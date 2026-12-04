# Parent / Framework / MRTS Orchestration

## Boundaries

Parent, Framework, and MRTS are separate source, Git, test, and delivery units:

- Parent: the repository root (`CONNECTOR_ROOT`)
- Framework: `modules/ModSecurity-test-Framework`
- MRTS: `modules/ModSecurity-test-Framework/tools/MRTS`

A Parent-root session may coordinate necessary Framework work without requiring the user to change the VS Code root, but Framework work remains a separate repository scope.

## Before Framework investigation or change

1. establish from repository evidence that Framework ownership is required;
2. read the active Framework `AGENTS.override.md` if present, otherwise `AGENTS.md`;
3. load its applicable Framework-local policies;
4. inspect Parent, Framework, and MRTS Git state separately;
5. record Framework goal/owned files/Parent impact/MRTS impact/delivery state in the task plan.

Do not copy reusable Framework logic into Parent merely to avoid crossing the repository boundary.

## Git and delivery

Parent and Framework changes never share a commit. Framework branch/commit/push/PR/CI/delivery use Framework-local policy and explicit Framework paths. Framework delivery never automatically updates the Parent gitlink.

If the current Parent task includes a Parent gitlink update, Framework change must first be remotely available and, when Parent integration depends on Framework `master`, the separately authorized Framework merge and exact Framework `master` SHA must be verified before the Parent change.

## Parent PRs with a Framework dependency

A Parent PR that depends on a Framework change waits for a separate submodule-update PR. This rule applies even to a dependency on one Framework commit.

1. Deliver the dependency separately in the Framework repository. Take the candidate from the official Framework `master` and verify the required CI and Secrets checks for its exact commit SHA.
2. Use [Update submodules](../../.github/workflows/update-submodules.yml) from Parent `master` to publish the dedicated submodule-update PR. Verify that it pins the checked Framework SHA containing the dependency. If the workflow chooses a different SHA after Framework `master` advances, verify that exact SHA before using the update PR.
3. After the dedicated update PR merges, bring the dependent PR up to date with Parent `master` and rerun its required checks.

The dependent PR inherits the Framework gitlink and corresponding revision pins from its Parent base. It must not stage, commit, or publish a Framework gitlink or revision-pin update directly.

## No Parent pointer update

When Framework task work is delivered but a Parent gitlink update is out of scope, preserve the Framework task branch/PR and, when safe and non-forcing, return the Framework worktree to the exact commit recorded by Parent. If local state prevents safe restoration, preserve it and report `framework_restoration_blocked`.

## MRTS

During Parent/Framework work, MRTS is organizationally read-only by default. Inspecting it does not grant write authority. A current user may separately select MRTS and enumerate permitted action classes; that starts an independent MRTS task under MRTS-local instructions and never implies a Framework or Parent gitlink update.

Do not claim filesystem-enforced MRTS denial unless current configuration/runtime evidence proves it.

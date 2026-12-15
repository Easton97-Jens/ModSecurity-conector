# Change Record: CR-20261215-maintenance-validator-repair

**Language:** English | [Deutsch](CR-20261215-maintenance-validator-repair.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261215-maintenance-validator-repair |
| Base revision | `b024f212607ca06107dbcb6b40c1054431d9f939` |
| Date (UTC) | 2026-12-15 |

## Problem, decision and acceptance

Tool updater run [49431001282](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/49431001282) resolved Sonar v8.5.1 although the frozen private diagnostic contract admits exactly v8.4.1. Exclude only the frozen Action from automatic candidates; reject drift in its reviewed lock identity. Reject explicit Sonar updates during candidate shape validation while retaining the existing exact private role check. Other Action/tool updates remain eligible. Add a focused Parent regression test for these boundaries.

## Commands and results

Isolated source probe: original candidate rejected; removing only the prohibited Sonar record permitted application of the remaining exact candidate to 13 files in a private test tree. Four focused unit tests and Python syntax compilation passed. No Sonar pin or maintenance update is published by this PR.

## Security impact and limits

No permissions, validation or Quality Gate relaxed. No MRTS or gitlink update. The operator's RTK/project environment and complete native CI checks were unavailable here; evidence is from an isolated scratch source tree. Draft PR only; no merge. The separate Framework repair must be integrated through the normal submodule maintenance path before restarting the original maintenance workflows on master.

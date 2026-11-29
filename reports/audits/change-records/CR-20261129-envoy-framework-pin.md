# Change Record: CR-20261129-envoy-framework-pin

**Language:** English | [Deutsch](CR-20261129-envoy-framework-pin.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-envoy-framework-pin |
| Date (UTC) | 2026-11-29 |
| Base revision | `fb4a0b5b3c1f8da85a8ca449a280cebb9dc6ddec` |

## Motivation and problem statement

The classic Envoy authorization fixture in the current Framework pin adds `/auth` to the request target. Framework [#199](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/199) preserves the downstream path and query that Parent [#468](https://github.com/Easton97-Jens/ModSecurity-conector/pull/468) inspects.

## Acceptance criteria

Pin `445bb43477db43d096f5ef21961aaca5266f67a5` and project it consistently into the lock and workflow references. Retain the Framework MRTS gitlink `488e75388d917615feecab91650c3278b9c78b1e`. The pinned fixture must preserve the request target.

## Implementation decision and rationale

The selected commit is the squash merge of Framework #199 and a descendant of the prior pin `801389bfc7973d771b32be758c2babe19a7c92f0`. It includes Framework #204 maintenance staging. The Parent component synchronizer regenerates the version lock and workflow projections.

## Changed files

`modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json`, 22 registered `.github/workflows/` projections and this English/German Change Record pair.

## Commands executed

`verify-framework-candidate-contract.py` passed with both the original and updated Parent lock. `sync-framework-component-versions.py --validate`, `--sync`, `--check` and `--verify-primary` passed. `generate_compiler_guides.py` completed. The pin diff passed `git diff --check`.

## Security impact

The Envoy fixture now preserves the request target expected by the authorization boundary in Parent #468. The pinned workflow references retain exact commit binding.

## Runtime evidence

The candidate contract checked the existing NGINX policy projection and candidate MRTS link. This is evidence of pin integrity. Envoy host acceptance belongs to Parent #468.

## Known limitations

The pin changes Framework-side fixture and test selection behavior. Envoy product behavior follows the Parent revision that runs the fixture.

## Remaining risks

Future Framework pins need matching lock and workflow references. The Envoy path contract depends on using the matching authorization template.

## Checks not run and rationale

Hosted checks run on the published PR. The user suspended local Sonar. Envoy host checks are tracked with Parent #468.

## Final diff and review status

The checked diff is the Framework gitlink, its registered projections and the paired record.

# Change Record: CR-20261214-request-body-hold-policy

**Sprache:** [English](CR-20261214-request-body-hold-policy.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-request-body-hold-policy |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `04527454e6f4f8a67f97cf62b06b8e28490c76a6` |

## Motivation und Problemstellung

Projektentscheidung vom 14.12.2026: Der Upstream darf Request-Body-Bytes vor dem Phase-2-Urteil nicht mehr erhalten. Inkrementelles Senden ist nur bei P4 erlaubt. Heute halten NGINX und lighttpd als Default; HAProxy HTX, Envoy ext_proc und Traefik nativ halten nur über Opt-in-Modi, und das Apache-Pre-Forward-Gate ist reines Design. Die Anforderung und ihre Acceptance-Evidenz waren nirgends festgehalten.

## Akzeptanzkriterien

Ein blocking-fähiges ausgewähltes Profil hält den Request-Body bis zum Common-P2-Urteil; ein P2-Deny lässt das Backend mit null Body-Bytes zurück, gezeigt durch eine Backend-Receipt-Probe mit Fixed-Length- und Chunked-Body in einem aktuellen Host-Lauf. Das Policy-Dokument hält diese Anforderung, den Ist-Zustand je Route und die Acceptance-Evidenz-Liste fest.

## Implementierungsentscheidung und Begründung

Ein Policy-Dokument neben der Runtime-Failure-Policy statt Leitfaden-Edits: die Leitfaden-Aussagen zum Ist-Zustand kommen separat (Draft-PR #557), und dieses Dokument definiert das Ziel, damit die Rollout-PRs je Connector eine feste Referenz haben. Keine Code-, Default- oder Check-Änderung in diesem Record.

## Geänderte Dateien

- `docs/connectors/request-body-hold-policy.md`
- `docs/connectors/request-body-hold-policy.de.md`
- dieses EN/DE-Change-Record-Paar

## Ausgeführte Befehle

- `check-bilingual-docs` (Framework-Makefile-Target): bestanden.
- Bilingual-Prüfung der Parent-CI (`connector_suite/.../check-bilingual-docs.py`): `bilingual docs ok`.
- `check-repository-path-references.py` (Parent-CI-Kopie): `PASS`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: sauber.

## Security-Auswirkung

Keine in diesem Record. Die Richtlinie stärkt das Schutzziel (keine Upstream-Body-Bytes vor dem P2-Urteil) und untersagt Präfix-Forwarding in Hold-Modi ausdrücklich; die Umsetzung folgt in Connector-Änderungen.

## Runtime-Evidence

Keine. Die Richtlinie legt eine Anforderung und Evidenzanforderungen fest; zu dieser Änderung gehört kein Host-Lauf.

## Bekannte Einschränkungen

Apache erfüllt die Richtlinie erst mit Implementierung und Host-Verifikation seines Pre-Forward-Gates. HAProxy, Envoy und Traefik erfüllen sie bis zur Default-Umstellung nur in ihren Opt-in-Modi. NGINX und lighttpd brauchen nur die Receipt-Probe-Evidenz.

## Verbleibende Risiken

Der Rollout je Connector muss DetectionOnly- und off-Profile streambar halten und darf Hold-Kapazität nicht zu einem stillen Forwarding-Fallback machen. Die Body-Inspection-Review-Matrix beschreibt Streaming-Grenzen weiter als Ist-Zustand, bis jede Route befördert ist.

## Nicht ausgeführte Prüfungen mit Begründung

Zu dieser Dokumentationsänderung gehören kein Runtime-Lauf, keine Framework-Matrix und kein lokaler Sonar-Lauf; SonarCloud läuft im Pull Request.

## Finaler Diff- und Review-Status

Entwurf zur Review. Nur Dokumentation; keine Framework-, MRTS-, Gitlink-, Workflow- oder Quellcode-Änderung.

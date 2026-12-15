# Change Record: CR-20261214-connector-todo-hold-refresh

**Sprache:** [English](CR-20261214-connector-todo-hold-refresh.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-connector-todo-hold-refresh |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `5de01ac9` (master nach #559/#562) |

## Motivation und Problemstellung

Die Connector-TODO-Listen beschreiben noch den Stand vor #559: Das Envoy-Template wird als nicht-`BUFFERED`-`STREAMED` beschrieben, die Hold-Modi als Opt-in, und die Request-Body-Hold-Richtlinie wird nicht referenziert. Die Listen sollen den nächsten Runner auf die korrekten offenen Tore zeigen.

## Akzeptanzkriterien

Alle sechs Connector-TODOs (EN/DE) tragen datierte Notizen vom 14.12.2026, die die Wirkung der Hold-Richtlinie je Connector nennen: die umgestellten Blocking-Bundle-Defaults für Envoy, HAProxy HTX und Traefik nativ, den bereits haltenden Zustand und das Backend-Receipt-Tor für NGINX und lighttpd sowie das reine Design des Apache-Gates als verbleibende Connector-Lücke. Kein Checkbox-Status ändert sich; es wird keine Evidence behauptet.

## Implementierungsentscheidung und Begründung

Datierte Annotationen statt Checkbox-Änderungen: Keines der annotierten Tore ist erfüllt, weil kein neuer Host-Lauf existiert; ein Abhaken würde Evidence erfinden. Die Annotationen nennen die gemergten Quellen (#549/#551/#554/#559, Framework #289/#295), damit der nächste Evidence-Lauf weiß, welcher Mechanismus auszuüben ist.

## Geänderte Dateien

- `connectors/{apache,envoy,haproxy,lighttpd,nginx,traefik}/TODO.md` samt `.de.md`-Gegenstücken
- dieses EN/DE-Change-Record-Paar

## Ausgeführte Befehle

- `check-bilingual-docs` (Parent-CI-Kopie): `bilingual docs ok`.
- `check-repository-path-references.py`: `PASS`.
- `check-doc-links.py`: `doc links ok`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: sauber.

## Security-Auswirkung

Keine. Nur Dokumentation; es wird kein Code, keine Konfiguration, kein Check und keine Evidence-Datei geändert.

## Runtime-Evidence

Keine. Die Annotationen beschreiben den gemergten Quellzustand und die künftige geforderte Evidence; zu dieser Änderung gehört kein Host-Lauf.

## Bekannte Einschränkungen

Die TODO-Kopfstatuszeilen (`supported_not_verified` / `NOT EXECUTED`) bleiben unverändert, weil kein kanonischer Lauf existiert; der offene Volllauf-Entscheid bestimmt sie.

Folgender Commit: Die Traefik-Phase-1-Dokumentationspunkte (Upstream-Traefik-Quellcode, Lizenz für eine Upstream-Integration) sind mit Begründung abgehakt — es wird kein Upstream-Traefik-Quellcode importiert, und die repo-eigenen Quellen tragen die Apache-2.0-Lizenz des Repositorys, gemäß `ORIGIN.md`.

Folgender Commit 15.12.2026: Die TODO-Annotationen bilden die gemergte CRS-Arbeit ab (Framework #297 gepufferte Envoy-Zelle, #298 Traefik-Hold-Zelle) und die h1-h2-Lane-Review; die AI-HANDOFF-Build-Tabelle und der generierte libmodsecurity-Compiler-Guide tragen die erneuerten Pins, und die ModSecurity-Konstanten des Guide-Generators sind auf v3.0.18 / 98f35453 gezogen.

## Verbleibende Risiken

Die Annotationen sind nachzuziehen, wenn das Apache-Gate landet oder die gepufferte Host-Evidence aufgezeichnet wird; erst dann können die referenzierten TODO-Punkte mit echter Evidence abgehakt werden.

## Nicht ausgeführte Prüfungen mit Begründung

Zu dieser Dokumentationsänderung gehören kein Runtime-Lauf, keine Framework-Matrix und kein lokaler Sonar-Lauf; SonarCloud läuft im Pull Request.

## Finaler Diff- und Review-Status

Entwurf zur Review. Nur Dokumentation; keine Framework-, MRTS-, Gitlink-, Workflow- oder Quellcode-Änderung.

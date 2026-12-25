# Change Record: CR-20261225-readme-connector-status

**Sprache:** [English](CR-20261225-readme-connector-status.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-readme-connector-status |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `267adf73ef8692085a8a2d495af995327a597f6b` |

## Motivation und Problemstellung

Die Root-README nannte die Connector-Profile, aber nicht, was jedes davon heute leistet. Ob ein Profil funktioniert und welche Lücken es hat, ergab sich erst aus mehreren Dokumenten.

## Akzeptanzkriterien

- Die Root-README zeigt den Status jedes logischen Profils weit oben, auf Englisch und Deutsch.
- Jede Aussage zum Verhalten stammt aus einer Messung der Basis-Revision.
- Der Text trennt Messungen aus der Entwicklung von aufgezeichneter Runtime-Evidence.

## Implementierungsentscheidung und Begründung

Direkt nach der Einleitung folgt eine Tabelle mit einer Zeile je Profil. Sie nennt den Stand, das Ergebnis der Phasen 1 bis 3, das Ergebnis der Phase 4 bei einer kleinen Antwort und die bekannten Lücken. Geplante Änderungen stehen in einem eigenen Satz, damit die Tabelle nur das heutige Verhalten enthält.

Die Dateien `capabilities.json` dienten nicht als Quelle, weil einige ihrer Werte nicht zum gemessenen Verhalten passen.

## Geänderte Dateien

- `README.md` und `README.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1. Hosts: Apache httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.29, Envoy 1.40.2, Traefik 3.8.3, lighttpd 1.4.85 und libModSecurity 3.0.19.

| Prüfung | Ergebnis |
| --- | --- |
| Build aller Connectoren aus der Basis-Revision | 0 Fehler, 0 Warnungen |
| Vergleich von neun Profilen mit den mitgelieferten Beispielen für Safe und Strict, je 52 Prüfungen | die Werte in der Tabelle |
| Request-Bodys von 4000 Byte bis 3 MiB, Header-Werte von 4000 bis 8000 Byte, 8 bis 120 parallele Anfragen | die Grenzen in der Tabelle |
| Dokumentationsprüfungen des Repositorys | gleiches Ergebnis wie auf der Basis-Revision |
| `gitleaks git` für diesen Commit | keine Funde |

## Security-Auswirkung

Nur Dokumentation. Die Tabelle nennt funktionale Grenzen, die Nutzer vor der Wahl eines Profils kennen müssen.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine Run-bezogene Runtime-Evidence erhoben oder beansprucht.

## Bekannte Einschränkungen

- Der Vergleich nutzte nur HTTP/1.1.
- Der HAProxy-Build enthielt die noch offene Änderung für eindeutige Transaktions-IDs. Sie beeinflusst das gemessene Verhalten nicht.
- `haproxy-spoe-spop` wurde nicht gemessen, weil es entfernt wird.
- `traefik-forwardauth` ließ sich nicht messen, weil Traefik das mitgelieferte Beispiel nicht lädt.

## Verbleibende Risiken

Die Tabelle veraltet, wenn sich ein Connector ändert. Eine Änderung am Verhalten eines Profils muss dessen Zeile anpassen.

## Nicht ausgeführte Prüfungen mit Begründung

- Runtime-Lifecycle des ausgewählten Kerns: Er braucht einen eigenen Lauf und berührt diese Dokumentationsänderung nicht.
- Lokaler Sonar-Secrets-Scan: Stattdessen hat `gitleaks` die Änderung geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud ausgeliefert.

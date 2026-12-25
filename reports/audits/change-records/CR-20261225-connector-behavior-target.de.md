# Change Record: CR-20261225-connector-behavior-target

**Sprache:** [English](CR-20261225-connector-behavior-target.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-connector-behavior-target |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation und Problemstellung

Die README zeigt, worin sich die Connectoren unterscheiden, aber keine Seite sagt, welches Verhalten richtig ist. Ohne gemeinsames Ziel lassen sich die Connectoren nicht angleichen.

## Akzeptanzkriterien

- Eine Seite nennt das erwartete Ergebnis für jede Phase und für `off`, `safe` und `strict`.
- Die Seite trennt das Ziel vom heutigen Stand.
- `envoy-ext-authz` und `traefik-forwardauth` sind als eingeschränkte Varianten benannt.
- HTTP/3 ist ein Ziel für jeden Host, der es unterstützt.
- Der Betreiber kann das Phase-4-Log in ein separates Log oder in das allgemeine Log schreiben lassen oder abschalten.

## Implementierungsentscheidung und Begründung

- Die Phase-4-Ergebnisse folgen der Seite, die `master` für vier Connectoren schon enthält. Das gilt auch für `off`: Dort wartet eine Antwort bis 64 KiB ebenfalls.
- Die Grenzwerte sind Mindestwerte: 1 MiB Request-Body, 90 zusätzliche Header, 120 parallele Anfragen.
- Erwogen wurde, das Ziel in die README aufzunehmen. Die README beschreibt den heutigen Stand, und beides zu mischen würde die Lücken verdecken.

## Geänderte Dateien

- `docs/connector-behavior-target.md` und `docs/connector-behavior-target.de.md`
- `docs/README.md` und `docs/README.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Framework-Prüfungen `check-bilingual-docs.py` und `check-doc-links.py` | Exit 0 |
| Vergleich von NGINX 1.31.11 und Apache 2.4.58 mit dem Ziel, HTTP/1.1 und HTTP/2 | `safe` und `strict` erreichen das Ziel mit dem Zurückhalten aus Pull Request 606; `off` noch nicht |

## Security-Auswirkung

Keine. Die Änderung enthält nur Dokumentation.

## Runtime-Evidence

Keine erhoben oder beansprucht. Der Vergleich ist eine Entwicklungsprüfung.

## Bekannte Einschränkungen

- `make check-connector-parity` ist verfügbar, sobald die Framework-Änderung `CR-20261225-connector-parity` gemergt und der Pin aktualisiert ist.
- `docs/phase4-mode-budget.md` beschreibt das heutige Verhalten von `off`, das vom Ziel abweicht.
- Der Status für eine Anfrage über einer Größengrenze ist noch offen.

## Verbleibende Risiken

Keine über die Einschränkungen hinaus.

## Nicht ausgeführte Prüfungen mit Begründung

- HAProxy, Envoy, Traefik und lighttpd wurden noch nicht mit dem Ziel verglichen.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request geliefert.

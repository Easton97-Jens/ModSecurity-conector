# Change Record: CR-20261211-lighttpd-spool-growth-rollback

**Sprache:** [English](CR-20261211-lighttpd-spool-growth-rollback.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-lighttpd-spool-growth-rollback |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `931d778a64ec7ccf150bd1039a210e6883a63f9d` |

## Motivation und Problemstellung

Beim Wachstum des Anfrage-Spools im Stock-Sidecar konnte B7 auf einem bereits
geöffneten Spool Blöcke belegen und danach an der erneuten Platz- oder
Fristprüfung scheitern. Die bisherige Rücknahme schloss nur einen neu
geöffneten Deskriptor. Der vergrößerte Spool konnte deshalb bis zum
Exchange-Cleanup belegt bleiben, ohne dass seine neuen Blöcke im gemeinsamen
Reservierungszähler standen.

Nach dem dedizierten Framework-Pin-Update scheiterte außerdem der native
Parent-Sonar-Workflow vor der Analyse: Er wählte
`/var/tmp/codex/ModSecurity-conector`, während das Framework native CI-Ausgaben
nun nur unter seinem privaten `TEST_STORAGE_ROOT` beziehungsweise `RUNNER_TEMP`
zulässt. Derselbe SDK-Schritt scheiterte auf Parent-`master` und in diesem PR.

## Akzeptanzkriterien

- Nach jedem fehlgeschlagenen Allokationsversuch bleibt kein vergrößerter
  Spool mit unberechneten Blöcken offen.
- Beim Verwerfen des Spools wird die bisherige gemeinsame Reservierung genau
  einmal freigegeben.
- Erfolgreiches Request-Framing und die bestehende Spoolgrenze bestehen die
  Komponentenverträge weiterhin.
- SDK- und Analysejobs der nativen CI nutzen einen privaten, kanonischen
  Speicher-Unterordner aus demselben Lauf, ohne die Framework-Pfadprüfung zu
  lockern.

## Implementierungsentscheidung und Begründung

Der Allokationsversuch wird unmittelbar vor `posix_fallocate()` markiert.
Scheitert er später, wird der Deskriptor auch bei einem vorhandenen Spool
geschlossen. Deskriptor und Exchange-Reservierung werden geleert; die alte
Reservierung wird unter dem bestehenden Budget-Lock abgezogen. Das Schließen
des gesamten Spools ist nötig, weil die fehlgeschlagene Nachprüfung den neu
belegten Bereich nicht sicher vom bisherigen trennen kann. Der Exchange
schlägt in diesem Pfad ohnehin fehl.

Der SDK-Schritt wählt nun einen privaten Unterordner `native-ci-storage` des
temporären Runner-Verzeichnisses und veröffentlicht die genaue native Wurzel
als Output. Analyse- und Berichtsschritt setzen dieselbe Speicherwurzel und
verwenden den Output. Der Runner-Kontext steht nur auf Schrittebene, wo
GitHub Actions ihn zulässt.

## Geänderte Dateien

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `.github/workflows/sonar-native-security.yml`
- Dieses englisch/deutsche Change-Record-Paar.

## Ausgeführte Befehle

- Stock-Sidecar mit dem gepinnten SDK aus dem geänderten Quelltext gebaut: PASS.
- Ein laufprivater C-Test reservierte zuerst ein Byte, vergrößerte denselben
  Spool über einen Allokationsblock und erzwang den Fehler der nachfolgenden
  Dateisystemprüfung. Die unveränderte Basis endete mit Code 96 und offenem
  Deskriptor; der geänderte Quelltext endete mit Code 0, geschlossenem
  Deskriptor und Budget null. Beide Builds nutzten C17 mit
  `-Wall -Wextra -Werror`.
- Gepinnte Framework-Vertragssuite gegen den geänderten Sidecar: 75 Tests,
  74 PASS, ein Umgebungs-Skip. Der Service-UID-Fall braucht eine gemappte
  Nicht-Root-UID/GID, die diesem Container fehlt.
- Suite nach dem Framework-Master-Pin auf diesem PR-Head erneut ausgeführt:
  75 Tests, 74 PASS, ein Service-UID-Umgebungs-Skip, 0 Fehler.
- Der native CI-SDK-Schritt auf Parent-Master und dem ersten PR-Head scheiterte
  mit `native CI root must be a canonical private external project child`.
  `actionlint` und ein direkter Aufruf des Framework-`external_root()` mit der
  neuen privaten Pfadstruktur bestanden lokal. Der gehostete SDK-/Zielscan
  muss auf dem nächsten PR-Head erneut laufen.
- `git diff --check`: PASS vor Ausfüllen dieses Records.

## Security-Auswirkung

Die Rücknahme stellt die gemeinsame Plattenbudget-Invariante nach
fehlgeschlagenem Wachstum wieder her. Framing, Authentifizierung und
Regelentscheidungen ändern sich nicht. Bei Erfolg schließt weiterhin das
normale Exchange-Cleanup den Spool.
Der Workflow behält die private Framework-Pfadprüfung und die
SDK-Provenienz-Übergabe bei. Nur der Speicherort laufprivater nativer
Analysedaten ändert sich.

## Runtime-Evidence

Der Rot/Grün-Test prüft die produktive C-Hilfsfunktion mit einem echten
temporären Spool und einem injizierten Fehler nach der Allokation. Die
Framework-Loopback-Suite prüft den C-Sidecar. Beides ist keine qualifizierte
Stock-Lighttpd-Hostausführung.
Für die native Sonar-Workflow-Korrektur liegt eine lokale Pfadvertragsprüfung
vor, noch kein erfolgreicher gehosteter SDK-/Scanner-Lauf auf dem geänderten
Head.

## Bekannte Einschränkungen

Der Service-UID-Fall bleibt lokal übersprungen, weil nur UID 0 gemappt ist.
Der offizielle Stock-Hostrunner verlangt weiterhin eine unabhängige
Betreiberattestierung der exakten Host-/Sidecar-Artefakte.
Der gehostete native Sonar-Workflow bleibt ungeprüft, bis der aktualisierte
PR-Head seine SDK- und Ziel-Quality-Gates abschließt.

## Verbleibende Risiken

Der injizierte Fehler wird in einem laufprivaten Regressionstest geprüft,
nicht in einem versionierten Framework-Test. Ohne diesen spezifischen
Fehlerpfad in der Vertragssuite kann eine spätere Regression den Fehler
wiederherstellen.
SDK- und Scanner-Job laufen auf getrennten gehosteten Runnern; ihre absolute
Speicherwurzel muss zur Artefaktübergabe aus demselben Lauf passen. Der neue
Pfad ist lokal geprüft und wartet auf gehostete Bestätigung.

## Nicht ausgeführte Prüfungen mit Begründung

Die offizielle Stock-Hostabnahme und der Service-UID-Test erreichten aus den
genannten Gründen lokal keinen PASS. PR-CI, Review und SonarQube Cloud werden
erst nach tatsächlicher Ausführung als Ergebnis eingetragen.

## Finaler Diff- und Review-Status

Der begrenzte Quelltext-Diff wurde geprüft. Dieser Record nennt nur
beobachtete lokale Checks. PR #521 ist offen; seine Checks müssen am
kommenden Workflow-Fix-Head vor einer Integration erneut laufen.

# Change Record: CR-20261203-auth-error-source-log-hardening

**Sprache:** [English](CR-20261203-auth-error-source-log-hardening.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-auth-error-source-log-hardening |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `70bec7f0ec53da41ae81e6096a376e7fe4208359` |

## Motivation und Problemstellung

Das Common-Autorisierungsfehlerlog gab eine vom Callback gesetzte Fehlerquelle
über `%s` aus. Eine Quelle mit CR/LF konnte eine zusätzliche Logzeile erzeugen.
Die Native-SonarQube-Cloud-Matrix der Basisrevision meldet S5145-Befunde für
diesen gemeinsamen Pfad in Traefik- und Envoy-Zielen. Diese Änderung härtet die
Logausgabe; ihr Pull Request benötigt noch eine eigene Cloud-Analyse.

## Akzeptanzkriterien

- Das Autorisierungs-Runtime-Fehlerlog gibt eine feste Quellenbezeichnung aus.
- Die Bezeichnungen `runtime`, `http_authorization_service`,
  `response_companion_transport` und `traefik_provenance` behalten ihre Bedeutung;
  jede andere Quelle wird zu `unknown`.
- Ein fehlschlagender vertrauenswürdiger Completion-Callback mit CR/LF-Quelle
  erzeugt genau eine erwartete stderr-Zeile und behält Fehlercode und
  HTTP-Fehlerstatus bei.
- Beide Common-Unit-Tests bestehen als normaler und als ASan-/UBSan-Build gegen
  die gepinnte libModSecurity mit Ausgaben außerhalb des Checkouts.

## Implementierungsentscheidung und Begründung

`authorization_error_source_label()` ordnet die Quelle vor dem Logaufruf
Literalen zur Übersetzungszeit zu. Der Regressionstest ruft den
vertrauenswürdigen Completion-Callback auf, fängt stderr im externen
Testarbeitsverzeichnis ab und prüft die vollständige Zeile. Er prüft außerdem
die bekannten Bezeichnungen und den Fallback bei einem Null-Fehlerobjekt.

## Geänderte Dateien

- `common/runtime/http_authorization_service.c`
- `common/tests/http_authorization_request_test.c`
- `reports/audits/change-records/CR-20261203-auth-error-source-log-hardening.md`
- `reports/audits/change-records/CR-20261203-auth-error-source-log-hardening.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `MODE=plain sh common/tests/run-unit-tests.sh` mit gepinntem libModSecurity-Präfix und externem Ausgabeziel | PASS: Capacity 64/128 und 31 Autorisierungsfälle, 0 Fehler |
| `MODE=asan sh common/tests/run-unit-tests.sh` mit gleichem Präfix und externem Ausgabeziel | PASS: beide Tests; keine ASan-/UBSan-Befunde |
| `git diff --check` für Produkt- und Teständerungen | PASS |

## Security-Auswirkung

Das Fehlerquellenfeld kann an dieser Logausgabe keine vom Callback gesteuerten
Zeilenumbrüche mehr einführen. Die Callback-Fehlerklassifikation und die
konfigurierte HTTP-Fehlerstatus-Policy bleiben wirksam; der Regressionstest
prüft dies.

## Runtime-Evidence

Der lokale Test führt den Common-Callback- und Fehlerantwortpfad mit der echten
gepinnten libModSecurity aus. Er liefert keine Traefik-, Envoy-, CRS- oder
Client-Wire-Runtime-Nachweise.

## Bekannte Einschränkungen

Die Quellen-Allowlist deckt dieses Autorisierungsfehlerlog ab. Andere
Logausgaben und davon unabhängige geerbte SonarQube-Cloud-Befunde benötigen eine
eigene Prüfung.

## Verbleibende Risiken

Eine neue legitime Quellenbezeichnung erscheint als `unknown`, bis sie
explizit in die Allowlist aufgenommen wird. Runtime-Fehler behalten ihre
Fehlercode-Bezeichnung.

## Nicht ausgeführte Prüfungen mit Begründung

Die gehostete Pull-Request-CI und die SonarQube-Cloud-Quality-Gates des aktuellen
Heads warten auf die Lieferung dieses Branches. Ihre Ergebnisse müssen vor der
Integration ausgelesen werden. Der Hauptagent führt manuelle Secrets-Scans über
die wiederhergestellte SSH-Bridge aus; lokale automatische Sonar-Hooks bleiben
auf Anweisung des Betreibers ausgesetzt.

## Finaler Diff- und Review-Status

Produkt- und Testdiff wurden lokal geprüft. Dieser Record behauptet kein
bestandenes Cloud-Quality-Gate, abgeschlossenes Pull-Request-Review oder eine
Master-Integration.

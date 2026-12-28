# Connector-CI-Einstiege

**Sprache:** [English](README.md) | Deutsch

## Ownership und Aufruf

Dieses Verzeichnis behält Produktpflege-/Buildhelfer und kleine authentifizierte
CI-Einstiege. Sämtliche Tests, Fixtures, Harnesses, Inventare, Provisionierung,
Evidence-Verarbeitung und Testreport-Generatoren gehören zum unabhängigen
Framework. Siehe [die Schnittstelle](../docs/test-ownership-migration.de.md) und
[Tests und Nachweise](../docs/testing-and-evidence.de.md).

Das Connector-Root-Makefile delegiert Testtargets an
`$FRAMEWORK_ROOT/connector_suite/connector.mk`. CI ruft gepinnte Framework-
Composite-Actions oder wiederverwendbare Workflows auf. Connector-Checkout,
exakte Revision, Framework-Checkout, Profil und vorhandener externer Ausgaberoot
werden explizit angegeben; der Produktcheckout wird nicht aus dem Skriptpfad
abgeleitet.

Bevor ein delegiertes Target lokal läuft, stellt `tools/ensure-python-env.py` den
Interpreter bereit: Es identifiziert eine virtuelle Umgebung über die exakte
`.python-version` und die Hashes der geprüften Locks und des Installers des
gepinnten Frameworks und befüllt sie ausschließlich über diesen
Framework-Installer. Ebenso installiert `tools/ensure-security-tools.py` die
gelockten Release- und Go-Sicherheitswerkzeuge zur Laufzeit in das laufprivate
`$RUNNER_TEMP/security-tools`; siehe
[CI-Security-Tooling](../docs/security/ci-security-tooling.de.md). Keiner der
beiden Helper ist ein Test- oder Provisionierungs-Harness, und keiner läuft in
CI. Siehe [Variablenreferenz](../docs/reference/variables.de.md).

## Produkt- und Vertrauensgrenzen

Produktkonfiguration, Abhängigkeiten, Build, Installation und Deployment bleiben
Connector-eigen. Produktbinärdateien benötigen das Framework nicht zur Laufzeit.
`ci/run-trusted-framework.py` und die vom Gate verlangten `ci/runtime/broker/`-
Einstiege authentifizieren geschützte Parent-Basis und Framework-Gitlink vor der
Auswahl privilegierten Testcodes. Kandidatenquellen sind kein vertrauenswürdiger
Code. Feste Tool-Allowlist und geschütztes Host-Gate bleiben Pflicht; fehlende
Hostvoraussetzungen bedeuten `BLOCKED`, niemals automatischen Fallback oder PASS.

Der Submodul-Updater führt seinen Kandidaten-Vertragsprüfer mit isoliertem Python
(`-I`) aus. Er expandiert Parent-Workflow-Wrapper mit Parsercode aus dem
committeten Parent-Framework-Gitlink und liest Action- und Producer-Daten aus der
exakten Framework-Revision im geprüften Parent-Lock. So sind Prüfungen vor und
nach der Synchronisierung unabhängig vom aktiven Framework-Checkout und
`FRAMEWORK_REVISION`. Kandidaten-Python wird nicht importiert; inkompatible
NGINX-Übergaben schlagen weiterhin fehl.

Der Updater wählt einen exakten Nachfolgecommit des Frameworks. Das Framework
verantwortet seine verschachtelte MRTS-Revision; Parent trifft keine eigene
MRTS-Release- oder Abstammungsentscheidung und lädt MRTS niemals herunter. Der
vorhandene Gitlink-Leser leitet `mrts_sha` aus genau diesem Framework-Commit ab
und übergibt den Wert explizit an Vertragsprüfer und Synchronisierung, damit der
Revisions-Lock konsistent bleibt. Allowlist-Prüfungen für verschachtelte Topologie
und URLs bleiben aktiv; ein initialisierter MRTS-Checkout ist nicht erforderlich.

## Offizielle Updater-Routen

[Update submodules](../.github/workflows/update-submodules.yml) wird vom
offiziellen Parent-Branch gestartet und wählt ein festes Repositorypaar. Es gibt
keine freie Eingabe für Branch oder Quell-URL.

| Parent-Branch | Offizieller Framework-Ref | Wartungsbranch |
| --- | --- | --- |
| `master` (der Repository-Defaultbranch) | `refs/heads/master` | `chore/update-submodules` mit der bisherigen geprüften Behandlung der Wartungszustände |
| `rust` | `refs/heads/rust` | `chore/update-submodules-rust-<run-id>-<run-attempt>`, für jeden Lauf/Versuch neu erstellt |

Die Rust-Route erfasst die vollständige Parent-SHA des gestarteten Laufs einmal.
Validator und Publisher checken genau diese Revision aus, statt einen späteren
Defaultbranch-Stand zu verwenden. Der Publisher prüft den offiziellen
Parent-`rust`-Stand vor dem Bezug seines App-Zugangsnachweises und erneut während
der Veröffentlichungsvorbereitung. Eine veränderte Basis lässt den Lauf
fehlschlagen. Auflösung des offiziellen Framework-Refs, Abstammungsprüfungen,
Kandidatenzustandsprüfung, read-only Sandbox, Dokumentversiegelung und Prüfungen
registrierter Pins/Pfade bleiben erforderlich.

Die Rust-Veröffentlichung akzeptiert nur einen fehlenden Wartungsbranch und
keinen passenden offenen PR. Ein vorhandener Branch oder PR lässt sie
fehlschlagen; Rust kann die bisherigen Master-Pfade für Aktualisierung oder
Wiederverwendung und deren Lease-gebundene Pushes nicht betreten. Eine spätere
erfolgreiche Veröffentlichung erstellt einen Draft PR mit Ziel `rust`, eigenem
Titel und Marker. Automatisches Mergen ist nicht aktiviert.

`validate_only` veröffentlicht weiterhin nichts. Es akzeptiert geschützte
offizielle `master`- oder `rust`-Refs und den bisherigen exakten Reparaturref
`fix/ci-enforce-readonly-submodule-validation`; der Reparaturpfad behält die
Master-Frameworkquelle. Sein Publisher wird übersprungen.

Workflow-Vertragstests gehören dem Framework und werden separat geliefert.
Die ausgewählte offizielle Framework-Revision muss vor einer Veröffentlichung
die aktuellen Kandidatenverträge erfüllen. Ein Featurebranch-Commit ersetzt
niemals den offiziellen Framework-Ref. Das Vorbereiten dieser Route aktualisiert
weder Gitlink noch Revisionspin, startet keinen Updater und erteilt keine
Merge-Freigabe.

## Auswahl und Evidence

Das Framework-Inventar bewahrt 100 Standardfälle / 80 Ausführungen und die
ursprünglichen 1893 On-demand-Fälle / 839 Ausführungen. Neue Migrationsregressionen
bleiben auf Abruf. Die Standardgrenze ist 100; Auswahl wird vor Ausführung
validiert. Retries erzeugen keine zusätzlichen unterschiedlichen Fälle.
Statische Prüfung, native Suite, Workflowerfolg, Build oder Konfigurationsladen
belegen weder gehosteten Verkehr noch Produkt-Promotion. Laufartefakte bleiben
außerhalb beider Quellcheckouts.

## Pflege

Testimplementierung und reine Testabhängigkeiten werden im Framework ergänzt.
Hier bleiben nur kleine gepinnte Integrationsaufrufe. Bei Vertragsänderungen
beide Sprachfassungen und den Change Record dieses Repositories aktualisieren.
Framework und Connector haben getrennte Branches, Commits und PRs; zuerst
Framework integrieren, danach Connector-Gitlink und vollständige SHA-CI-Verweise.
Ein Testlauf erteilt keine Merge-Freigabe.

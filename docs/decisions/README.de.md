# Architekturentscheidungsrecords

**Sprache:** [English](README.md) | Deutsch

## Schnellorientierung

Architecture Decision Records (ADRs) erklären **warum** dauerhafte technische
Entscheidungen getroffen wurden. Sie sind keine Runtime-Statusberichte.
Verwenden Sie einen ADR, wenn eine Entscheidung auch nach Änderungen an
Implementierungsdetails verständlich bleiben soll; für aktuelles Verhalten
gelten die aktuellen Connector-/Build-/Test-Dokumente und für beobachtete
Ergebnisse die aktuelle Run-Evidence.

## Zweck und Geltungsbereich

Dieses Verzeichnis ist der schlanke Ort für Architecture Decision Records
(ADRs) des Connector-Produkt-Monorepos. Es hält dauerhafte Entscheidungen fest,
deren Alternativen, Sicherheitsauswirkung, Test-/Evidence-Auswirkung und
Dokumentationsauswirkung überprüfbar bleiben müssen. Es ist kein Ort für
generierte Berichte, Runtime-Artefakte oder eine rückwirkende Umschreibung der
Historie.

Beim Anlegen dieses Verzeichnisses gab es weder einen versionierten ADR-Prozess
noch einen einzelnen ADR. Dieses README etabliert den Prozess; es ist selbst
kein ADR.

## Wann ein ADR anzulegen ist

Ein ADR ist vor oder zusammen mit einer wesentlichen Entscheidung anzulegen,
die eine Repository-Grenze, einen gemeinsamen Produktvertrag, eine Lifecycle-
Invariante, eine Sicherheitsgrenze oder Ort/Bedeutung wiederverwendbarer Tests
und Evidence ändert. Ein kleines Implementierungsdetail bleibt in seinem
zugehörigen Change Record, sofern seine Begründung keine spätere
connectorübergreifende Arbeit leiten wird.

Jeder ADR wird in diesem Verzeichnis als englisch-deutsches Paar namens
`ADR-<number>-<short-slug>.md` und `ADR-<number>-<short-slug>.de.md`
versioniert. Technische Literale, Status, Datum, Links, Codeblöcke und Tabellen
bleiben in beiden Dateien gleich. Den zugehörigen Change Record festhalten und
betroffene Konzept-, Architektur-, Konfigurations-, Sicherheits- und
Connector-Dokumentation aktualisieren.

## Verpflichtende Vorlage

Für jeden neuen ADR diese Vorlage verwenden. Jeden Platzhalter in
Winkelklammern ersetzen.

~~~text
# ADR-<number>: <title>

## ID
ADR-<number>

## Status
proposed | accepted | superseded | deprecated

## Date
YYYY-MM-DD

## Context
<problem, constraints, and evidence boundary>

## Decision
<decision and scope>

## Alternatives
<alternatives and why they were not selected>

## Consequences
<positive, negative, migration, and ownership consequences>

## Security impact
<trust, data, limits, failure, and residual-risk impact>

## Test and evidence impact
<required contract tests, runtime evidence, and non-claims>

## Affected documentation
<paths that must be updated>
~~~

## Vorhandene Records

Status `accepted` beschreibt die Entscheidung, keine vollständige Implementierung oder Runtime-Abnahme. Die jeweiligen Records nennen offene Nachweise. ADR-001/002 wurden nicht angelegt; neue IDs dürfen vorhandene Records nicht überschreiben.

| ID | Entscheidung | Implementierungsgrenze |
| --- | --- | --- |
| [ADR-003](ADR-003-shared-p1-p4-lifecycle-semantics.de.md) | Gemeinsame P1–P4-Semantik | Eigenständige Profil-/Host-Abnahme bleibt erforderlich. |
| [ADR-004](ADR-004-rpath-and-zeroize.de.md) | Finale SDK-Verlinkung und sichere Speicherlöschung | ELF-/Laufzeitprüfung pro Artefakt; keine Host-Abnahme daraus. |
| [ADR-005](ADR-005-native-host-bindings.de.md) | Native Host- und getrennte Dienstprofile | Zieltopologie; native ABIs und vollständige Evaluierung offen. |
| [ADR-006](ADR-006-rust-library-selection.de.md) | Bibliotheken für konkrete Anforderungen | Auswahlregel; vollständiger Kandidaten-/QA-Audit offen. |
| [ADR-007](ADR-007-parallel-processing.de.md) | Geordnete Transaktionen und begrenzte Parallelität | Mehrkern-Worker und FFI-Nachweis offen. |

## Evidence-Grenze

Ein ADR darf Code, Konfiguration, Tests, Berichte oder einen Change Record
zitieren, muss aber `verified`, `documented_not_runtime_verified`,
`compatibility_only`, `unknown` und `out_of_scope` wie im
[Repository-Konzept](../repository-concept.de.md) unterscheiden. Ein ADR macht
ohne abgegrenzte kanonische Evidence keinen Runtime-PASS- oder
Production-Ready-Claim.

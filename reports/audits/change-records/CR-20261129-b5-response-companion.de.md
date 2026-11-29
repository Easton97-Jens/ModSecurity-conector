# Change Record: CR-20261129-b5-response-companion

**Sprache:** [English](CR-20261129-b5-response-companion.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-b5-response-companion |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Envoy `ext_authz` und Traefik `forwardAuth` rechneten offene Übergaben und übernommene Antworten auf dasselbe Budget von 64 Plätzen an. Langlebige Antworten belegten sowohl dieses Budget als auch Worker des privaten MRC1-Transports.

## Akzeptanzkriterien

Ein erfolgreiches `CLAIM` gibt sofort Übergabekapazität frei. Die Runtime lässt bis zu 64 offene Übergaben und insgesamt 128 aktive oder offene Companions zu. Der Runtime-Listener lässt 144 Worker zu, der generische Backend-Listener 64. Die bestehenden Korrelationsprüfungen und das Fail-Closed-Verhalten bleiben wirksam.

## Implementierungsentscheidung und Begründung

Die Übergabe reserviert vor der erfolgreichen Autorisierung einen Platz für die Transaktion. Unter demselben Lock werden offene Reservierungen gezählt und an ihre Session übergeben. Der Pool erhält stabile Adressen für belegte Einträge. Jeder Eintrag speichert die unveränderliche kanonische ID zur Duplikatprüfung, während die Transaktion den vollständigen Phasenvertrag hält. So wird der große Vertrag im erweiterten Pool nicht dupliziert.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`
- `common/runtime/msconnector_runtime.h`
- `common/runtime/response_companion_transport.c`
- `common/runtime/response_companion_transport.h`
- `common/docs/transaction-phase-contract.md`
- `common/docs/transaction-phase-contract.de.md`
- `reports/audits/change-records/CR-20261129-b5-response-companion.md`
- `reports/audits/change-records/CR-20261129-b5-response-companion.de.md`

## Ausgeführte Befehle

- Die strikte C17-Kompilierung gegen libModSecurity `v3.0.17` und der ergänzende Zulassungs- und Cleanup-Test des Kandidaten bestanden.
- `EngineResponseLimits.test_native_response_transport_precommit_release_and_reuse` bestand mit Framework `987cd75434a7fd46d18b5140cc35e45ec36a57c7` und libModSecurity `v3.0.17`.
- `EngineResponseLimits.test_native_transaction_companion_serialization_and_phase_contracts` erreichte eine unabhängige Strict-Profil-Assertion in der gepinnten Fixture. Die isolierte Assertion schlug in der Basis-Revision und im Kandidaten identisch fehl. Die vorangegangenen Prüfungen zur Kapazität, Wiederverwendung und zum Cleanup liefen erfolgreich.
- `NativeLifecycleObserverTests.test_actual_companion_typed_joins_eos_and_failed_ownership_controls` bestand.
- Die Syntaxprüfung des Transports mit `-Wall -Wextra -Werror` und `git diff --check` bestanden.
- `make check-bilingual-docs check-doc-links` und `ci/tools/new-change-record.py check` bestanden.

## Security-Auswirkung

Ein Replay kann einen übernommenen Eintrag weder übernehmen noch freigeben. Der Ablauf offener Übergaben lässt aktive Einträge bei ihrer Session. Shutdown schließt die Zulassung und erlaubt bestehenden Sessions die Freigabe oder den Abbruch. Bei ausgeschöpftem Gesamt- oder Übergabebudget lehnt die Autorisierung die Anfrage ab. Das private Protokoll und die Peer-Prüfungen bleiben gleich.

## Runtime-Evidence

Die lokalen Tests verwendeten die tatsächliche Common Runtime und libModSecurity. Der MRC1-Test prüfte den lokalen Unix-Socket-Transport. Die ergänzende Prüfung deckte 65 gleichzeitig übernommene Sessions, beide Zulassungsgrenzen, Wiederverwendung, einmaligen Claim und Cleanup beim Shutdown ab.

## Bekannte Einschränkungen

Die Grenzen gelten pro Dienstprozess. Anhaltende Überlast kann das gemeinsame Gesamtbudget weiterhin ausschöpfen.

## Verbleibende Risiken

Die Änderung erweitert die begrenzte Kapazität und trennt offene Übergaben in der Zulassung von laufenden Antworten. Verkehrsklassen im selben Prozess konkurrieren weiterhin um das Gesamtbudget.

## Nicht ausgeführte Prüfungen mit Begründung

Der Betreiber hat lokale Sonar-Prüfungen ausgesetzt. Host-Traffic- und Protokollmatrizen lagen außerhalb dieser Änderung.

## Finaler Diff- und Review-Status

Der abgegrenzte Parent-Diff wurde unabhängig auf Ownership und Ressourcen geprüft. Das Entfernen der ungenutzten vollständigen Vertragskopie behob die beim Review und beim ersten nativen Testlauf festgestellte Regression bei der Stack-Größe. Die lokale Prüfung deckt die geänderte Runtime und den Transport ab.

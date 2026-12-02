# Change Record: CR-20261202-traefik-native-run-only-provenance

**Sprache:** [English](CR-20261202-traefik-native-run-only-provenance.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-traefik-native-run-only-provenance |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Der native Traefik-Dienst konnte echten Common-Phasenabschluss- und Cleanup-Ereignissen keine betreiberseitige Laufidentität zuordnen. Die vollständige Trusted-Provenance-API verlangt zusätzlich unabhängig bekannte Fall- und Verbindungskennungen, über die dieser Dienst nicht verfügt. Eine Laufidentität darf diese Fakten nicht erfinden.

## Akzeptanzkriterien

Optionales betreiberseitiges `--run-id` mit 1–128 ASCII-Zeichen aus `[A-Za-z0-9._:-]` akzeptieren; fehlende, leere, ungültige, zu lange oder doppelte Werte und reine Konfigurationsprüfung damit abweisen. Laufidentität vor P1 kopieren. Bisheriges Verhalten ohne Angabe und den vollständigen Trusted-Provenance-Vertrag erhalten. Echte Phasen- und Cleanup-Ereignisse müssen unbekannte Fall-/Verbindungskennungen auslassen; gefälschte Requestmetadaten dürfen den Betreiberwert nicht ersetzen.

## Implementierungsentscheidung und Begründung

`msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id` als schmale Common-API ergänzen. Sie validiert und kopiert nur das Lauftoken vor nativem P1 tief; vorhandene vollständige Provenienz verlangt weiterhin alle drei Kennungen. Ereignisse übernehmen Fall-/Verbindungsfelder nur bei deren Vorhandensein. Traefik akzeptiert `--run-id` nur für `--serve`, validiert vor dem Start, kopiert in diensteigenen Speicher und verwendet die neue API. Protokoll- und Regelentscheidungssemantik ändern sich nicht. Das vorhandene Traefik-README-Paar nennt nun den aktuellen Framework-Runtime-Pin `TRAEFIK_VERSION=3.7.17`.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`
- `common/runtime/msconnector_runtime.h`
- `connectors/traefik/src/traefik_engine_service.c`
- `common/README.md`
- `common/README.de.md`
- `connectors/traefik/src/README.md`
- `connectors/traefik/src/README.de.md`
- `connectors/traefik/README.md`
- `connectors/traefik/README.de.md`
- Dieses EN/DE-Change-Record-Paar. Persistente wiederverwendbare C-Regressionen gehören zum separaten Framework-Auftrag und nicht in diesen Parent-Commit.

## Ausgeführte Befehle

- `rtk bypass env BUILD_ROOT=... MODSECURITY_INCLUDE_DIR=... MODSECURITY_LIB_DIR=... sh connectors/traefik/build/build-engine-service.sh`: bestanden, echter C17-Build mit `-Wall -Wextra -Werror` und C++-Engine-Link.
- Taskprivater C17-CLI-Harness `native-provenance-tests/engine_cli_test`: Tokengrenzen, ungültige Kodierungen, doppelte/fehlende Werte, bisherige Auslassung und Ablehnung bei reiner Konfigurationsprüfung bestanden.
- Taskprivater C-Lebenslauf-Harness mit tatsächlicher libmodsecurity `native-provenance-tests/run_only_test`: ungültige Run-IDs, unveränderte vollständige Provenienzablehnung, maximales Token, kopierte Laufidentität, echtes P1–P4 und Cleanup, Isolation gefälschter Header und bisheriges Verhalten bestanden.
- `rtk bypass env ... make framework-native-selftest NATIVE_TEST_TARGET=traefik-engine` mit Framework `e828ee130968fecd8e4be6b76f7591d6dbcb84b5`: bestanden, native Spezialtests des Dienstes auf dem schmutzigen Parent-Kandidaten.
- Aktuelle Framework-Funktionen `event_record_violation`, `sanitized_event` und `json_schema_errors` auf allen neun tatsächlichen Common-Ereigniszeilen: bestanden; unbekannte Transportkennungen bleiben abwesend.
- Der erste native Testaufruf stoppte vor Testausführung wegen fehlendem Ausgabeverzeichnis; der zweite wegen fehlendem expliziten kurzen Socket-Elternverzeichnis. Der korrigierte Aufruf bestand.

- Vorhandene fokussierte Module für Common-Provenienz und Traefik-Dienst/Shutdown: **18/18 bestanden**, einschließlich bisheriger Negativkontrollen für vollständige Provenienz und tiefe Kopie.

- `make check-bilingual-docs check-doc-links`: nach Materialisierung des unveränderten exakt gepinnten Framework `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` im isolierten Parent bestanden; EN/DE-, Repositorypfad- und Linkprüfungen bestanden. Der erste Lauf scheiterte an fehlenden Links, weil das Submodul dieses Worktrees uninitialisiert war.
- `ci/tools/new-change-record.py check`: bestanden (nur Struktur).
- `git diff --check`: bestanden.

## Security-Auswirkung

Nur Betreiberaufrufdaten können das vertrauenswürdige Lauftoken setzen. BEGIN-Daten und HTTP-Header bleiben unvertrauenswürdige Requestmetadaten und können es nicht überschreiben. Begrenzte Validierung weist Whitespace, Steuerzeichen, Nicht-ASCII und Pfadsyntax ab. Es wird keine Fall- oder physische Verbindungsidentität abgeleitet. Vorhandene vollständige Provenienz, Fehlerbehandlung, Socketisolation und Regelentscheidungen behalten ihren Vertrag.

## Runtime-Evidence

Private Belege liegen unter `/var/tmp/codex/ModSecurity-conector/runs/t07-resume-20261202/native-provenance-tests/`; der Produktbuild unter `native-provenance-build/`. Der direkte Common-Lebenslauf führt echte libmodsecurity v3.0.17 und eine nicht disruptive P4-Regel aus und erzeugt P1/P2/P3/P4-Phasenabschlussereignisse und abschließendes natives/Vertrags-Cleanup mit `run_id=operator-run-1`, nachdem das Aufrufertoken verändert wurde. Dies ist ein Engine-/Dienstnachweis und keine kanonische Traefik-Hostabnahme.

## Bekannte Einschränkungen

Run-only-Metadaten belegen keinen Transportfall, keine physische Downstream-Verbindung, keine Streamidentität und keine Verbindungswiederverwendung. Echte Host-/Clientproben müssen diese Fakten unabhängig liefern. Ein positiver nicht disruptiver Regeltreffer benötigt weiterhin seine separate Audit-/Requestkorrelation. Die progressive Traefik-Route erhält keine P4-Deny-Fähigkeit vor Commit.

## Verbleibende Risiken

Neue gehostete CI, SonarCloud und kanonische Traefik-H1/H2-Belege für das finale Parent-/Framework-Paar bleiben separate Lieferanforderungen. Hier wird kein Master-Merge und kein veröffentlichter PR behauptet.

## Nicht ausgeführte Prüfungen mit Begründung

Lokale Sonar-CLI/Hooks sind durch die ausdrückliche Nutzeranweisung ausgesetzt. Keine breite Connectormatrix, Sanitizer oder unbeteiligte Standardinventarerweiterung wurde ausgeführt. Externes jsonschema fehlt; stattdessen wurde der repositoryeigene Schemavalidator verwendet.

## Finaler Diff- und Review-Status

Quell-Diff auf Tokengrenzen, Lebensdauer, unverändertes Verhalten bei Auslassung, erhaltene vollständige Provenienzvalidierung und abwesende unbekannte Identitätsfelder geprüft. Dokumentation als EN/DE-Paare gepflegt. Dokumentations-, Change-Record- und Diffprüfungen bestanden. Der unabhängige lesende Security-Review fand keinen wesentlichen Befund. Die vorhandene bestandene Regression zum Cleanup-Sinkfehler deckt denselben laufgebundenen Cleanup-Pfad ab, erhält den IO-Fehler und verhindert wiederholtes natives Free. Der lokale Taskcommit hält dieses begrenzte Ergebnis fest; kein Push, PR oder Merge wird behauptet.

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

Der Merge-Kandidat vom 3. Dezember integriert Parent-master `7c498c19b16e280bb7973491a25339b2e3f56f49` (SPDX-Header und Berichtsregeln) normal in PR #487. Auf Quellmerge `265766d0a5a0e2e6e3ffa2bc695318ec33fbfb39` bestanden mit explizit gebundenem Framework `b9d8d8b6ccbda35c49a1744f426f3c0a8069bd11` die fokussierten Provenienz-/Engine-Vertragsmodule **19/19**, der frische C17-Engine-Build ohne Warnungen, die einfachen Common-Kapazitäts-/Parser-Units und `python3 -P ci/tools/spdx-headers.py --check`. Der erste fokussierte Aufruf stoppte vor den Tests wegen fehlendem expliziten Profil; der korrigierte Aufruf mit `CONNECTOR_TEST_PROFILE=h1`, `ON_DEMAND_TESTS=1` bestand. Build-, Temporär- und Logdateien bleiben außerhalb des Checkouts. Nach Materialisierung des unveränderten durch Parent gepinnten Framework `3d7ac0666e924a1cb36118b3efa6a1e93e48c3be` bestanden `make check-bilingual-docs check-doc-links` mit explizitem PR-Framework-Testroot, `ci/tools/new-change-record.py check`, `ci/tools/generate-connector-config-reference.py --check` und `git diff --check`. Kein Framework-Commit/-Ref, Gitlink oder MRTS-Checkout wurde geändert.

Der anschließende Upstream-Parent-#497-Merge verwendet `5e2199dc84c2848bf05251307acdb6b2c4b9a441` und aktualisiert ausschließlich Framework-Gitlink, dessen Lock und 22 registrierte Workflow-Projektionen von `3d7ac066` auf `5e2dfc17`. MRTS bleibt auf `488e75388d917615feecab91650c3278b9c78b1e` gepinnt; dieser zweite Basissync führt keine Common-/Traefik-Produktquellenänderung ein. Auf Quellmerge `53ecb4b416fbb9c6c38b0737add4ae61c50d402c` bestanden erneut die 19 fokussierten Tests, Kandidatenvertrag, nativer Pin-/Projektions-`--check`, SPDX- und EN/DE-/Pfad-/Linkprüfungen. Der erste Synchronisiereraufruf wies `common.sh` außerhalb seines erlaubten temporären Runnerroots korrekt ab; der korrigierte Aufruf verwendete den exakt aus Git extrahierten Datenblob unter `RUNNER_TEMP` und bestand.

Parent-master rückte erneut durch den automatisierten #498-Commit `f823be9541d053afcb82980caba2ecdd8ab89de7` vor. Seine 24 geänderten Pfade projizieren bereits das offiziell integrierte Framework `1b8a0905ea503240e471d5acece7e90890d4cfdf` in Gitlink, Lock und 22 registrierte Workflows; MRTS bleibt unverändert. Diese geerbte Integration macht einen doppelten Chat07-Gitlink-PR überflüssig. Der normale Quellmerge `a0ef8c069e105c60cf8b3e3fb72cae5375a8159a` ändert gegenüber dem zuvor geprüften Quellmerge keine Common-/Traefik-Produktbytes. Mit dem exakten offiziellen Framework-Pin als Testroot bestanden alle 19 fokussierten Tests, native Projektionsprüfung und Kandidatenvertrag, SPDX, EN/DE-/Pfad-/Linkprüfung und generierte Konfigurationsreferenzprüfung. Daraus wird keine frische Vollmatrix- oder aktuelle Kandidaten-Hostqualifikation abgeleitet.

## Security-Auswirkung

Nur Betreiberaufrufdaten können das vertrauenswürdige Lauftoken setzen. BEGIN-Daten und HTTP-Header bleiben unvertrauenswürdige Requestmetadaten und können es nicht überschreiben. Begrenzte Validierung weist Whitespace, Steuerzeichen, Nicht-ASCII und Pfadsyntax ab. Es wird keine Fall- oder physische Verbindungsidentität abgeleitet. Vorhandene vollständige Provenienz, Fehlerbehandlung, Socketisolation und Regelentscheidungen behalten ihren Vertrag.

## Runtime-Evidence

Private Belege liegen unter `/var/tmp/codex/ModSecurity-conector/runs/t07-resume-20261202/native-provenance-tests/`; der Produktbuild unter `native-provenance-build/`. Der direkte Common-Lebenslauf führt echte libmodsecurity v3.0.17 und eine nicht disruptive P4-Regel aus und erzeugt P1/P2/P3/P4-Phasenabschlussereignisse und abschließendes natives/Vertrags-Cleanup mit `run_id=operator-run-1`, nachdem das Aufrufertoken verändert wurde. Dies ist ein Engine-/Dienstnachweis und keine kanonische Traefik-Hostabnahme.

## Bekannte Einschränkungen

Run-only-Metadaten belegen keinen Transportfall, keine physische Downstream-Verbindung, keine Streamidentität und keine Verbindungswiederverwendung. Echte Host-/Clientproben müssen diese Fakten unabhängig liefern. Ein positiver nicht disruptiver Regeltreffer benötigt weiterhin seine separate Audit-/Requestkorrelation. Die progressive Traefik-Route erhält keine P4-Deny-Fähigkeit vor Commit.

## Verbleibende Risiken

Parent-PR #487 ist veröffentlicht; sein früherer Head `fefe862a96ab0cbbc47c64c67950212f8cd1f8cc` bestand 22/22 gehostete Workflows, alle sechs Pflichtkontexte und drei explizite SonarCloud-Projekt-Quality-Gates mit null neuen offenen/bestätigten Issues und null neuen Hotspots. Diese Beobachtungen qualifizieren keinen späteren Merge-Kandidaten. Der normale aktuelle Basissync ist bei dieser Record-Aktualisierung lokal und ungepusht; neue exakte Head-CI/SonarCloud- und abschließende Mergeprüfungen bleiben Pflicht. Es wird kein Mastermerge behauptet.

Die beobachteten Hostreceipts auf Parent `b11289710eeac443f8b71b03eb2726d0004a19b1` / Framework `b9d8d8b6ccbda35c49a1744f426f3c0a8069bd11` bleiben historisch: ausgewähltes kanonisches Native H1 11/11, klassisches MRC1 H1 6/6, Native TLS-H2 22/22, MSC2-forwardAuth TLS-H2 8/8 und drei CRS-H1-Kontrollen mit getrennter Parent-Attestierung. Der aktuelle Mastermerge ändert 168 Common-/Traefik-Quellblobs ausschließlich durch SPDX-Präfixe; exakte Präfixnormalisierung stellt deren alte Bytes wieder her, während 44 weitere Dateien unverändert sind. Dieser Quellvergleich ist keine neue Hostausführung und benennt alte Receipts nicht in aktuelle Head-Runtimeabnahmen um. Vollmatrix/Produktionsreife, das generische Hostruntime-Evidenzobjekt und direkter terminaler ACK-Empfang bleiben außerhalb dieses begrenzten API-Nachweises.

## Nicht ausgeführte Prüfungen mit Begründung

Lokale Sonar-CLI/Hooks sind durch die ausdrückliche Nutzeranweisung ausgesetzt. Keine breite Connectormatrix, Sanitizer oder unbeteiligte Standardinventarerweiterung wurde ausgeführt. Externes jsonschema fehlt; stattdessen wurde der repositoryeigene Schemavalidator verwendet.

## Finaler Diff- und Review-Status

Quell-Diff auf Tokengrenzen, Lebensdauer, unverändertes Verhalten bei Auslassung, erhaltene vollständige Provenienzvalidierung und abwesende unbekannte Identitätsfelder geprüft. Dokumentation als EN/DE-Paare gepflegt. Dokumentations-, Change-Record- und Diffprüfungen bestanden. Der unabhängige lesende Security-Review fand keinen wesentlichen Befund. Die vorhandene bestandene Regression zum Cleanup-Sinkfehler deckt denselben laufgebundenen Cleanup-Pfad ab, erhält den IO-Fehler und verhindert wiederholtes natives Free. Der aktuelle lokale Merge-Kandidat erhält den bestehenden veröffentlichten PR-Umfang und die Upstream-SPDX-/Berichtsregeln. Abschließende aktuelle Head-CI und Merge-Disposition werden erst nach ihren autoritativen Ergebnissen erfasst.

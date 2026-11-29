# Change Record: CR-20261129-b1-parallel-common-runtime

**Sprache:** [English](CR-20261129-b1-parallel-common-runtime.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-b1-parallel-common-runtime |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Die Common-C-Laufzeit serialisierte jede native Transaktionsphase durch eine einzige `atomic_flag`-Spinsperre. Der Go-Adapter von Envoy und die nativen und HTTP-Autorisierungsdienste von Traefik hatten zusätzliche breite Sperren. Unter paralleler Last warteten dadurch unabhängige Anfragen aufeinander.

## Akzeptanzkriterien

Unabhängige Transaktionen können sich bei der nativen Auswertung überlappen; Phasen und Bereinigung einer einzelnen Transaktion bleiben geordnet. Gemeinsame Ereignisse behalten eine lückenlose Integritätskette, und Ersatz-Transaktions-IDs bleiben eindeutig. Native Builds und begrenzte Funktionstests bestehen. Die Änderung behauptet weder Host-Durchsatz noch CRS-Kapazität oder produktives Timeout-Verhalten.

## Implementierungsentscheidung und Begründung

Die Common-Operationssperre entfällt für native Phasen. Ein blockierender Mutex schützt nur die gemeinsame JSONL-Ereignissenke und ihre Hash-Kette; ein atomarer Zähler vergibt Ersatz-IDs. Adapter müssen jede Transaktion exklusiv besitzen und vor der Zerstörung der Laufzeit alle Transaktionen beenden. Envoy verwendet eine abbrechbare Sperre je Transaktion und einen kurzen Engine-Mutex für Registrierung und Lebensdauer. Bei Traefik besitzt jeder Engine-Worker seine Sitzung; der HTTP-Autorisierungspfad sperrt nur gemeinsame Trusted-Binding- und Companion-Callbacks. Das MRC1-Common-Backend lässt Callbacks unabhängiger Sitzungen parallel laufen.

Ein abgelaufener doppelter Response-Companion-CLAIM darf eine aktiv geleaste Transaktion nicht lösen. Daher wird Besitz vor Ablauf geprüft. Das Traefik-Bereitschaftsflag wird zwischen Threads atomar veröffentlicht.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`, `.h`, `http_authorization_service.c` sowie `response_companion_transport.c`, `.h`.
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`.
- `connectors/traefik/src/traefik_engine_service.c` und `traefik_forwardauth_service_main.c`.
- Gekoppelte Dokumentation für Common, Envoy und Traefik sowie dieser Change Record.
- `modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json` und die generierten Framework-Versionsprojektionen in 22 Parent-Workflows.

Dauerhafte Regressionstests gehören in das getrennte Framework-Repository. Framework-PR [#201](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/201) wurde per Squash als `801389bfc7973d771b32be758c2babe19a7c92f0` in Framework-`master` gemergt. Diese Parent-Änderung setzt den Framework-Gitlink und die zugehörigen Versionsprojektionen auf diesen gemergten Commit.

## Ausgeführte Befehle

Der kontrollierte Common-Probe baute die tatsächlichen C-Laufzeiten von Basis und Kandidat gegen die System-libModSecurity und prüfte Überlappung, Allow/Block, nativen Lebenszyklus und doppelten CLAIM. Auf 100 Warmläufe folgten zwei Wiederholungen mit je 400 vollständigen Transaktionen pro Workerzahl, 1.000 synthetischen Phase-1-URI-Regex-Passregeln und einer Blockregel. Die Builds von Envoy Composite, Traefik forwardAuth und Traefik Engine des Kandidaten bestanden. Die gepinnten Framework-Tests für Traefik Native und Protokoll bestanden. Die zweisprachige Parent-Dokumentation und Framework-Dokumentationsprüfungen bestanden. Die ausgewählte Framework-`common`-Gruppe bestand 7/7 Ausführungen gegen die saubere Parent-Basis und den B1-Kandidaten.

Parent-`master`-Änderung #469 wurde als `06bdc546f21612c31d7a15bcd96f9b759534f080` in den B1-Branch gemergt. Die kombinierte B1/B5-Laufzeit bestand die Prüfungen auf Überlappung unabhängiger Phasen, abgelaufenen doppelten CLAIM während einer Lease, MRC1-Freigabe/Wiederverwendung und nativen Lebenszyklus. Der begrenzte B5-Kapazitätsprobe bestand die Prüfungen mit 65 geclaimten Transaktionen, der Grenze von 128 aktiven Transaktionen, Slot-Wiederverwendung/Replay und Shutdown mit Owner-Drain/Retry. Diese Prüfungen decken das kombinierte Quellverhalten ab; sie belegen keine produktive Kapazität.

Mit der gemergten Framework-Revision als Pin bestand das ausgewählte Parent-`common`-Inventar 7/7 Ausführungen (10 Fälle), einschließlich beider zuvor fehlschlagenden Ereignissenken-Fixtures. Der native Parallelitätsprobe bestand 1/1 gegen den kombinierten B1/B5-Quellstand. Der finale PR-Head von Framework #201 erreichte nachträglich zwölf erfolgreiche Checks, drei erwartete Skips, ein bestandenes SonarQubeCloud Quality Gate und null offene Befunde.

## Security-Auswirkung

Die globale Engine-Spinsperre macht eine teure Transaktion nicht mehr zu einem laufzeitweiten Stau. Exklusiver Besitz je Transaktion und registrierte Lebensdauer verhindern gleichzeitige Mutation oder Zerstörung einer aktiven Transaktion. Die Korrektur der Lease-Reihenfolge schließt einen Ablaufpfad, über den ein doppelter CLAIM nach Freigabe paralleler Callbacks eine verwendete Transaktion lösen konnte. Ereignisschreiben und Integritäts-Hashes bleiben serialisiert; Fehlerentscheidungen folgen weiterhin den vorhandenen Fail-Closed-Pfaden.

## Runtime-Evidence

Die Basis scheiterte bei den deterministischen Prüfungen auf Überlappung unabhängiger Phasen und auf einen abgelaufenen doppelten CLAIM während einer Lease; der Kandidat bestand beide sowie nativen Lebenszyklus und Allow/Block-Kontrollen. Im synthetischen Benchmark lagen die mittleren abgeschlossenen Transaktionen pro Sekunde bei 1/2/4 Workern bei 375,666/469,094/382,646 für die Basis und 328,615/669,202/1440,624 für den Kandidaten. Alle zwölf gemessenen Läufe schlossen 400 Transaktionen ohne Fehler ab. Probe und Rohmessungen liegen als aufgabenbezogene externe Evidence unter `/var/tmp/codex/ModSecurity-conector/runs/b1-parallel-runtime-20261129/common-probe/`.

## Bekannte Einschränkungen

Der Benchmark verwendet synthetische Regeln auf einem gemeinsam genutzten Build-Host; absolute Zeiten schwanken. Er ist kein CRS- oder echter Envoy-/Traefik-Hosttest. Der erste externe Probe prüft beim doppelten CLAIM Lease-Metadaten ohne nativen Transaktionszeiger; der Framework-Folgetest prüft den aktiven Zeiger. Im ersten Benchmark war die Ereignisdatei deaktiviert. Aussagen über Kapazität, Latenzperzentile oder weniger 5xx auf produktiven Hosts werden nicht getroffen. Die Ereignissenken-Fixture des früheren Parent-Pins extrahierte das entfernte `runtime_operation_lock` und scheiterte beim Testaufbau. Der gemergte Framework-PR #201 korrigiert diese Fixture und bleibt mit dem alten Parent kompatibel; die frische Parent-CI mit dem aktualisierten Pin steht noch aus.

## Verbleibende Risiken

libModSecurity und die Adapter benötigen weiterhin CI-Prüfungen auf dem aktuellen Head und Lastqualifizierung auf echten Hosts, bevor operative Kapazitätsannahmen geändert werden. Framework #201 wurde mit ausdrücklicher Erlaubnis des Nutzers vor Abschluss seiner CI auf dem aktuellen Head gemergt; diese abschließenden PR-Head-Prüfungen bestanden später. Parent-PR [#471](https://github.com/Easton97-Jens/ModSecurity-conector/pull/471) bleibt ein Entwurf, bis frische CI- und SonarQubeCloud-Ergebnisse für den aktualisierten Parent-Head vorliegen. Keine Sonar-Finding-Einstufung und kein Quality Gate wurden geändert, um einen Erfolg zu erzielen.

## Nicht ausgeführte Prüfungen mit Begründung

Der Nutzer hat alle lokalen Sonar-Arbeiten für diese Aufgabe ausgesetzt; ein lokaler Sonar-Erfolg wird nicht behauptet. Envoy- und Traefik-Host-Binärdateien waren lokal nicht verfügbar. Daher wurden Latenz und Timeout-Verhalten auf diesen Hosts nicht gemessen. Frische Parent-CI- und SonarQubeCloud-Ergebnisse nach dem Framework-Pin-Update werden im PR und Aufgabenplan getrennt berichtet; frühere Ergebnisse gelten nicht als Verifikation dieses neuen Heads.

## Finaler Diff- und Review-Status

Der Review umfasste die Common-Zustandszuordnung, jede entfernte Engine-Sperre, Envoy-Lebensdauer und -Bereinigung, Traefik-Worker und -Callbacks, die Lease-Reihenfolge, die Integration mit #469 sowie den abschließenden Diff. Der Parent-Framework-Pin verweist auf den gemergten Framework-Commit `801389bfc7973d771b32be758c2babe19a7c92f0`. Abschließende Validierung und PR-Head werden im PR und Aufgabenplan berichtet.

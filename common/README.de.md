# Common connector-neutrale Schicht

**Sprache:** [English](README.md) | Deutsch

## Response-Beobachtungen und Regelmetadaten

`msconnector_transaction_contract.response_body_bytes` ist eine sättigende
`uint64_t`-Beobachtung. `msconnector_transaction_counter_add` erhält bei
`UINT64_MAX` monotone Zähler ohne zusätzliches Auslieferungslimit.
Request-Zähler und Host-Allokations-/Speicherlimits behalten ihre geprüfte
Ressourcensemantik.

Common-Quell- und Binärnutzer müssen mit passenden Headern neu bauen:
`msconnector_runtime_body_progress.bytes_seen`, `bytes_inspected` und
`bytes_retained` sind ebenfalls `uint64_t`. Vorhandene JSON-Event-Bytefelder
unterstützen bereits `uint64_t`. Native Chunk-Längen-APIs verwenden weiter
`size_t`; Request-`SIZE_MAX`-Guards und Allokations-/Speicherprüfungen bleiben aktiv.

`msconnector_transaction_contract_supersede_response` beendet ausschließlich
einen gesunden, noch nicht committeten direkten P1/P2-Besitzer nach der
Response-Konfigurationsübergabe durch den Host. Phasenmasken und Allow-Entscheidung
bleiben erhalten; P3/P4-Ausführung wird nicht behauptet. Normaler Abschluss und
Cleanup bleiben bei unvollständigen Besitzern streng.

`msconnector_rule_id_extract_from_message` akzeptiert den vollständigen
geordneten nativen Engine-Metadatensatz und dessen `\xHH`-Escapes. Fehlende,
fehlerhafte oder mehrdeutige Datensätze leeren die Ausgabe; bloße
`id`-/`[id]`-Ausschnitte in Match-Daten sind keine Metadaten. Aufrufer müssen bei
unbekannter Korrelation die disruptive Entscheidung bewahren; der native
NGINX-Vertrag verwendet den geschlossenen Fehlerpfad. Die neuere C-Liste
geloggter IDs besitzt kein Attribut für die verursachende disruptive Regel;
ihr erstes oder letztes Element ist daher kein sicherer Ersatz.


## Zweck und Grenze

\`common/\` enthält wiederverwendbare connector-neutrale Contracts und Helfer,
die Adapter-Implementierungen gemeinsam verwenden. Es kann Request-, Response-,
Transaction-, Intervention-, Status-, Origin-, Logging-, Capability- und
Evidence-Shapes modellieren, ohne von einem Apache-, NGINX-, HAProxy-, Envoy-,
Traefik- oder lighttpd-SDK abzuhängen.

Es ist weder ein universeller Host-Adapter noch eine Server-ABI oder ein
Runtime-Nachweis. Host-Lifecycle-Hooks, Protocol-Framing,
Server-Konfigurations-Glue und client-sichtbares Enforcement bleiben im
zuständigen Connector-Baum. Ein erfolgreicher Common-Compile oder Contract-Check
ist kein Production-, CRS-, Full-Matrix- oder Runtime-Verification-Claim.

## Struktur und Source of Truth

| Pfad | Zweck | Source of Truth / Ablageregel |
| --- | --- | --- |
| \`include/msconnector/\` | Öffentliche C-first neutral types und Contracts | Header definieren die gemeinsame Interface-Shape. Hier nur connector-neutrale Deklarationen halten. |
| \`src/\` | Neutrale C-Implementierungen | Eine \`.c\`-Implementierung samt zugehörigem Header-Level-Contract zusammen ergänzen; siehe [src-Notizen](src/README.de.md). |
| \`runtime/\` | Wiederverwendbare lokale Decision-Service-/Runtime-Unterstützung | Muss host-neutral bleiben und darf nicht zu einer Server-Hook-Implementierung werden. |
| \`rules/\` | Eingecheckte targeted smoke rules | Repository-Testinputs, keine Aussage über vollständige Rule-Coverage. |
| \`scripts/\` | Lokale Test-/Evidence-Helfer | Nur portable Helfer ohne Host-SDK- oder System-Path-Abhängigkeit ergänzen. |
| \`tests/\` | Parent-lokale Prüfungen der Common-Runtime | \`runtime_concurrency_bench.c\` und \`run-runtime-concurrency.sh\` treiben echte Transaktionen mit 1 bis N Threads; siehe \`make test-common-runtime-concurrency\`. \`runtime_companion_capacity_test.c\` und \`http_authorization_request_test.c\` sind Unit-Tests; siehe \`make test-common-unit\`. Derselbe Runner baut die Connector-Decoder-Tests in \`connectors/traefik/tests/\` und \`connectors/haproxy/tests/\`; sie liegen bei ihren Connectoren, weil Common-C-Quellen keinen Connector-Code einbinden dürfen. |
| \`docs/\` | Aktuelle Common-Grenznotiz | Die [Common-Designnotiz](docs/design.de.md) fasst die aktuelle Common-Grenze zusammen; die [Common-Architektur](../docs/architecture.de.md) bleibt der aktuelle Dokumentationsindex für Grenzen und Ownership. |

Die eingecheckten Header und der Source sind maßgeblich für den Shared-Code-
Contract. Das Root-[Makefile](../Makefile) ist maßgeblich für
Validierungs-Targets. Generierte Evidence und Connector-Capabilities sind keine
Source of Truth für die Common-API.

## Wohin Änderungen gehören

Einen neuen neutralen Type in \`include/msconnector/\` und seine Implementierung
in \`src/\` ablegen, nur wenn er ohne Host-SDK kompiliert und einen klaren
connector-neutralen Owner hat. Einen portablen Smoke-/Evidence-Helfer in
\`scripts/\` oder \`runtime/\` mit zugehörigem Test oder Check ablegen.
Designentscheidungen in \`docs/\` und der aktuellen Architekturdokumentation
festhalten.

Keine Apache-Module, NGINX-Direktiven, HAProxy-SPOE-/HTX-Verarbeitung,
Envoy-Filter, Traefik-Middleware, lighttpd-Module-Hooks, Host-Build-Glue oder
Server-Header hier ablegen. Keine Runtime-Ausgaben, Caches, externen
Source-Trees, Download-Artefakte, Secrets oder connector-lokalen Test-Cases
committen.

## Variablen und Platzhalter

Das Root-Makefile besitzt diese Eingaben. Vollständige Definitionen und
Sicherheitsregeln stehen in der [Variablenreferenz](../docs/reference/variables.de.md).
Die Begriffe für Ownership, Interventionen und Lifecycle-Phasen stehen im
[Glossar](../docs/reference/glossary.de.md).

| Name | Lokale Bedeutung | Pflicht, Format und Beispiel |
| --- | --- | --- |
| \`MSCONNECTOR_C_STD\` | C-Sprachmodus für die Common-Helper-Kompilierung | Optional; Repository-Default ist \`c17\`. Einen unterstützten Modus wie \`c17\`, \`c23\` oder \`c2y\` nur mit passendem Target und Compiler-Support verwenden. |
| \`MSCONNECTOR_CFLAGS\` | Compiler-Flags für Common-Helper | Optional; Repository-Default ist \`-std=$(MSCONNECTOR_C_STD) -Wall -Wextra -Werror\`. \`$(MSCONNECTOR_C_STD)\` ist Make-Syntax, die die benannte Make-Variable expandiert; nicht als Literal in eine Shell kopieren. |
| \`MSCONNECTOR_COMPILER_ID\` | Compiler-Executable-ID für Standard-Erkennung | Optional; Default ist der Basisname von \`CC\`. Einen installierten Compiler-Namen wie \`clang\` nur bei bewusster Übersteuerung der Erkennung angeben. |
| \`BUILD_ROOT\` | Generierter Build-/Check-Workspace | Optional und vom Root-Makefile abgeleitet. Ein Override muss ein absolutes beschreibbares Verzeichnis außerhalb des Checkouts sein, etwa \`/srv/modsecurity-work/build\`; kein Source- oder Secret-Ort. |
| \`<repository-root>\` | Reiner Dokumentationsplatzhalter für den absoluten Checkout-Root | Er benennt den Checkout mit \`common/\` und \`Makefile\`; \`/srv/src/ModSecurity-conector\` ist ein portables Beispiel. Winkelklammern nicht in ein Kommando aufnehmen. |

Keiner dieser Werte ist ein Secret. Keine Credentials, Token-Werte oder
benutzerspezifischen Pfade in Header, Source, Testausgabe oder Dokumentation
aufnehmen.

## Relevante Targets

| Target | Zweck und Ergebnisgrenze |
| --- | --- |
| \`make check-common-helpers\` | Kompiliert und führt den isolierten Common-Helper-Smoke mit den gewählten C-Flags aus. Exit \`0\` deckt nur diesen Check ab. |
| \`make check-common-sdk-contract\` | Prüft SDK-nahe Common-Contract-Erwartungen, ohne eine Host-Integration zu belegen. |
| \`make check-common-security-contract\` | Prüft Common-Security-/Data-Flow-Constraints. Kein Penetration-Test. |
| \`make check-common-memory-safety\` | Führt den fokussierten Memory-Safety-Contract des Repositorys aus. Er beweist nicht sämtliches Runtime-Memory-Verhalten. |
| \`make check-common-flow-integrity\` | Prüft Flow-/Ownership-Wiring auf Contract-Ebene. |
| \`make check-directive-parity\` | Prüft die Parität gemeinsamer Directive-Specs; connector-spezifisches Host-Parsing bleibt außerhalb von \`common/\`. |
| \`make test-common-runtime-concurrency\` | Baut den Nebenläufigkeits-Harness gegen die gepinnte libModSecurity (\`MODSECURITY_INCLUDE_DIR\`, \`MODSECURITY_LIB_DIR\`), meldet den Durchsatz für 1 bis \`THREADS\` Threads, prüft die Hash-Kette der Events und führt einen ThreadSanitizer-Build aus. Das Ausgabeverzeichnis (\`OUTPUT_ROOT\` oder \`RUNNER_TEMP\`) muss absolut sein und außerhalb des Checkouts liegen. Der Durchsatz wird gemeldet, nicht geprüft; er ist keine Host- oder CRS-Performance-Evidence. Der Workflow \`common-runtime-concurrency.yml\` führt ihn wöchentlich und bei jedem Pull-Request aus. |
| \`make test-common-unit\` | Baut die Common-Unit-Tests gegen die gepinnte libModSecurity (dieselben Variablen wie oben) als normalen und als AddressSanitizer-/UndefinedBehaviorSanitizer-Build. \`runtime_companion_capacity_test\` füllt Response-Companion-Registries über die öffentliche Runtime-API bis zu ihren Pending- und Gesamtgrenzen: die Standardwerte (64 und 128), konfigurierte Grenzen bis zum Maximum von 1024 und die Runtime-Schlüssel \`response_companion_*\` mit ihren Grenzen. Er prüft beide Ablehnungszähler und die Warnzeile (Review-Punkt B5). \`http_authorization_request_test\` führt 31 Fälle durch den Common-Autorisierungs-Request-Parser: Request-Line, Header-Syntax, Body-Framing, URI-Override, doppelte Sicherheits-Header und Host (Review-Punkt B10). \`traefik_engine_protocol_test\` (60 Fälle) prüft die Decoder des nativen Traefik-Engine-Protokolls: Frame-Kopf, BEGIN, RESPONSE_HEADERS und OUTCOME. \`haproxy_spop_payload_test\` (77 Fälle) prüft die SPOP-Decoder für Varint, HELLO und NOTIFY (Review-Punkt B10). Derselbe Workflow führt diese Tests vor dem Benchmark aus, wöchentlich und bei jedem Pull-Request. CI baut mit GCC; Clangs \`-Wconversion\` meldet zusätzlich Vorzeichenwechsel von Enum nach int in bestehenden HAProxy-Quellen, daher braucht der SPOP-Test GCC. |
| \`make lint\` | Enthält diese Strukturchecks plus weitere Repository-Checks; erzeugt keine kanonische Runtime-Evidence. |

Vor der Wertung eines Ergebnisses als Implementierungs- oder Runtime-Claim die
[Common-Architektur](../docs/architecture.de.md), den
[Testing-Guide](../docs/testing-and-evidence.de.md) und den
[Evidence-Guide](../docs/testing-and-evidence.de.md) verwenden.

## Vertrauenswürdige Laufidentität

`msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id`
akzeptiert ein betreibereigenes Lauftoken mit 1–128 ASCII-Zeichen aus
`[A-Za-z0-9._:-]`. Fehlende oder ungültige Werte werden vor nativem P1
abgewiesen; das Token wird vor dem ersten nativen Callback tief kopiert. Die
API liefert laufgebundene Phasenabschlussereignisse und Ereignisse nach
tatsächlichem Cleanup, ohne `transport_case_id` oder `connection_id` zu
befüllen. Sie belegt weder physischen Transport noch einen Testfall. Niemals
einen HTTP-Header oder ein anderes unvertrauenswürdiges Requestfeld in dieses
Argument übernehmen.

Die vorhandenen `*_with_trusted_provenance`-APIs behalten ihren vollständigen
Vertrag: Lauf-, Transportfall- und Verbindungskennung müssen sämtlich nichtleere
gültige Tokens sein; Verbindungswiederverwendung muss der Adapter unabhängig
feststellen. Die gewöhnlichen Begin-APIs behalten ihr bisheriges Verhalten ohne
Laufmetadaten.

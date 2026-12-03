# HAProxy-Quellcode

**Sprache:** [English](README.md) | Deutsch

`haproxy_spoa_agent_starter.h` / `.c` behalten die lokale Starter-Entscheidungs-API;
`haproxy_spoa_main.c` bietet `--describe` an.
`haproxy_spop_diagnostic_runtime.c` implementiert den SPOP-Dienst mit seinen
produktiven und Legacy-Serve-Befehlen. `haproxy_modsecurity_binding.h` / `.c`
besitzen die libmodsecurity-Transaktions-, Body-, Interventions- und
Fehlerbehandlung. `haproxy_modsecurity_mapper.h` / `.c` adaptieren die
Hostmetadaten. Produktive Legacy-Auswertungshelfer bleiben im Binding, weil der
Legacy-SPOP-Server sie aufruft.

Der Produktbuild `make -C connectors/haproxy build-modsecurity-binding` erzeugt
`libhaproxy-modsecurity-binding.a`. Er baut kein Testprogramm mehr und verlinkt
nicht mehr das Common-Testergebnismodell. Compile-/Link-Proben für die
SDK-Kompatibilität bleiben im Produktbuild, einschließlich der
Verfügbarkeitsprobe für die optionale Liste geloggter IDs. Diese Liste benennt
nicht die ursächlich disruptive Regel; weder ihr erster noch ihr letzter
Eintrag ist maßgeblich. Disruptive Regelkorrelation verwendet ausschließlich
validierte Metadaten des tatsächlichen Interventionsdatensatzes. Fehlende oder
mehrdeutige Metadaten dürfen einen Block nicht in Allow umwandeln; erforderliche
Baseline-API-Prüfungen bleiben unverändert.

Eingebettete Starter-, Binding- und SPOP-Regressionsdefinitionen gehören nun zum
gepinnten Framework unter `connector_native_tests/connectors/haproxy/src/`.
Der eigenständige Binding-Treiber liegt unter
`connector_suite/adapters/haproxy/src/haproxy_modsecurity_binding_self_test.c`.
Produktprogramme bieten `--self-test` und `--runtime-self-test` nicht mehr an.

Aus dem Connector-Wurzelverzeichnis wird mit explizitem `ON_DEMAND_TESTS=1` eines
der benannten Spezialtargets über `make -C connectors/haproxy` aufgerufen:
`self-test-spoa`, `self-test-spoa-runtime`, `self-test-modsecurity-binding` oder
`self-test-modsecurity-binding-crs`. Das CRS-Target verlangt zusätzlich ein
`MODSECURITY_RULE_PREAMBLE_FILE`, das eine vorhandene Präambel bezeichnet. Das
Framework verlangt den expliziten Checkout samt Revision und externe Ausgaben,
erhält alle Assertions und aktiviert diese Spezialbestände nicht standardmäßig.

Weitere Harnesses und Fixtures gehören zum Framework unter
`connector_suite/adapters/haproxy/`. Natives HTX und SPOE/SPOP mit einem
Response-Companion bleiben getrennte Laufzeitprofile. Quellcode, Kompilierung
und lokale Selbsttests allein belegen weder Host-Lifecycle noch Response-Body.

## Teile der SPOP-Runtime

`haproxy_spop_diagnostic_runtime.c` ist eine Übersetzungseinheit. Die Datei
enthält die Includes und die Kommandozeile und bindet dreizehn private Teile in
fester Reihenfolge ein. Jeder Teil darf die Definitionen der Teile davor
nutzen, deshalb bleiben seine Funktionen `static`. Teile nicht aus anderen
Dateien einbinden.

| Teil | Inhalt |
| --- | --- |
| `haproxy_spop_runtime_types.h` | SPOP-Konstanten, Runtime-Grenzen und gemeinsame Zustandstypen |
| `haproxy_spop_runtime_support.h` | Signale, serialisierte Logzeilen, private Dateien und Socket-I/O mit Deadline |
| `haproxy_spop_runtime_wire.h` | Varint- und Typed-Data-Kodierung und -Dekodierung |
| `haproxy_spop_runtime_notify.h` | NOTIFY-Anfragemodell und Argument-Parser |
| `haproxy_spop_runtime_frames.h` | ACK-set-var-Payloads, HELLO-Aushandlung, Frames senden und empfangen |
| `haproxy_spop_runtime_config.h` | Agent-Konfiguration: Defaults, Schlüssel und Laden der Datei |
| `haproxy_spop_runtime_decision_log.h` | JSON-Decision-Log und Phase-4-Common-Events |
| `haproxy_spop_runtime_transactions.h` | Peer-Grenzen, Transaktions-Cache und NOTIFY-Fehlerergebnisse |
| `haproxy_spop_runtime_production.h` | Produktive NOTIFY-Verarbeitung und Annahme von Owner-Tasks |
| `haproxy_spop_runtime_owner_queue.h` | Nativer Owner-Thread und seine begrenzte Task-Queue |
| `haproxy_spop_runtime_native_bridge.h` | Brücke von Owner-Tasks zur nativen ModSecurity-Entscheidung |
| `haproxy_spop_runtime_connections.h` | Legacy-Auswertung, NOTIFY-Verteilung, Verbindungs-Worker und Accept-Loop |
| `haproxy_spop_runtime_agent.h` | Agent-Logs, Engine-Start und begrenzter Abbau der Runtime |

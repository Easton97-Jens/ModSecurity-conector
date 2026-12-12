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

Ein begrenzter Snapshot vor und nach P4 beobachtet neue nativ geloggte Regel-IDs.
Vollständige Beobachtungen enden mit `phase_complete`, auch bei null Matches;
fehlende oder inkonsistente optionale API-Daten ergeben `observation_incomplete`.
Der SPOP-Owner schreibt diese Beobachtungen bei erfolgreichem Allow-EOS vor
RELEASE. Ohne OUTCOME bleiben Hostaktion und Clienttransport unbeobachtet; ein
später validiertes OUTCOME erhält eine eigene `host_outcome`-Zeile.

Parent-P4-Snapshot- und EOS-Regressionsseams unter `connectors/haproxy/tests`
laufen über `make test-common-unit` mit expliziten nativen Abhängigkeitspfaden
und externem `OUTPUT_ROOT`. Beide optionalen API-Varianten und die Plain- und
Sanitizer-Modi des Runners werden abgedeckt. Kontrollierte native EOS-/RELEASE-
Seams belegen Komponentenverhalten, keine vollständige Hostausführung oder
H2-Streamisolation.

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

## Module der SPOP-Runtime

Die SPOP-Runtime wird als einzelne Module kompiliert.
`haproxy_spop_diagnostic_runtime.c` enthält die Kommandozeile und `main`.
Zwölf Module enthalten den Rest. Alle binden den privaten Header
`haproxy_spop_runtime_internal.h` ein, der die gemeinsam genutzten Makros,
Typen, Funktionen und Zustände deklariert. Alles andere bleibt im Modul
`static`. Produktcode außerhalb der Runtime bindet weder die privaten Header
noch ein Modul ein; nur Tests nutzen die private Schnittstelle.

Die Makefile-Variable `SPOP_RUNTIME_SOURCES` nennt zuerst die Hauptdatei und
dann jedes Modul einmal. Das Framework liest diese Liste; ein neues Modul
gehört deshalb dort hinein.

| Datei | Inhalt |
| --- | --- |
| `haproxy_spop_runtime_internal.h` | Private Schnittstelle: gemeinsame Makros, Typen, Funktionsprototypen und Zustände |
| `haproxy_spop_runtime_types.h` | SPOP-Konstanten, Runtime-Grenzen und gemeinsame Zustandstypen |
| `haproxy_spop_runtime_support.c` | Signale, serialisierte Logzeilen, private Dateien und Socket-I/O mit Deadline |
| `haproxy_spop_runtime_wire.c` | Varint- und Typed-Data-Kodierung und -Dekodierung |
| `haproxy_spop_runtime_notify.c` | NOTIFY-Anfragemodell und Argument-Parser |
| `haproxy_spop_runtime_frames.c` | ACK-set-var-Payloads, HELLO-Aushandlung, Frames senden und empfangen |
| `haproxy_spop_runtime_config.c` | Agent-Konfiguration: Defaults, Schlüssel und Laden der Datei |
| `haproxy_spop_runtime_decision_log.c` | JSON-Decision-Log und Phase-4-Common-Events |
| `haproxy_spop_runtime_transactions.c` | Peer-Grenzen, Transaktions-Cache und NOTIFY-Fehlerergebnisse |
| `haproxy_spop_runtime_production.c` | Produktive NOTIFY-Verarbeitung und Annahme von Owner-Tasks |
| `haproxy_spop_runtime_owner_queue.c` | Nativer Owner-Thread und seine begrenzte Task-Queue |
| `haproxy_spop_runtime_native_bridge.c` | Brücke von Owner-Tasks zur nativen ModSecurity-Entscheidung |
| `haproxy_spop_runtime_connections.c` | Legacy-Auswertung, NOTIFY-Verteilung, Verbindungs-Worker und Accept-Loop |
| `haproxy_spop_runtime_agent.c` | Agent-Logs, Engine-Start und begrenzter Abbau der Runtime |

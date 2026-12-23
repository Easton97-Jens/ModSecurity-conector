# Eigenständiges Envoy ext_authz

**Sprache:** Deutsch | [English](README.md)

`envoy-ext-authz` ist ein dünner Einstieg in dieselbe native Anwendung wie
`engvoyext_proc`. Er wählt das kanonische Profil `envoy-ext-authz` und bietet
standardmäßig gRPC-Authorization.Check sowie den verpflichtenden Response-only-
ext_proc-Observer an. P1/P2 und P3/P4 erhalten dieselbe ursprüngliche Core-
Transaktion über CompanionRegistry. Alle SDK-Aufrufe laufen über die Native-
Engine-Brücke und modsecurity-rs; die separate Prototyp-Engine entfällt.

## Konfiguration und Kompatibilität

Ausführungsname und Port 50051 bleiben erhalten. Standardlistener ist
`127.0.0.1:50051`; der bisherige Wildcard-Standard des Prototyps wird durch die
Loopback-Anforderung des kanonischen Composite ersetzt. Ausdrücklicher
Nicht-Loopback-Listener oder `ENGVOYEXT_PROC_COMPOSITE=0` wird vor Bereitschaft
zurückgewiesen.

Beide Programme verwenden die vorhandene Operator-Umgebung `ENGVOYEXT_PROC_*`.
Genau eine nicht leere Eingabe `ENGVOYEXT_PROC_RUNTIME_CONFIG` oder
`ENGVOYEXT_PROC_RULES_FILE` ist zu wählen. Nur der eigenständige Einstieg nutzt
seine vorhandene `rules/poc.conf`, wenn beide Eingaben vollständig fehlen.
Ausdrücklich leere oder mehrdeutige Eingaben sind Fehler und wählen niemals
diesen Demonstrations-Fallback.

Mit den gewählten SDK-Include-/Bibliothekswurzeln bauen. Für Operator-Betrieb:

```sh
rtk bypass env ENGVOYEXT_PROC_RUNTIME_CONFIG="$RUNTIME_CONFIG" \
  ENGVOYEXT_PROC_LISTEN=127.0.0.1:50051 \
  cargo run --locked --package modsecurity-connector-envoy-ext-authz \
  --bin envoy-ext-authz
```

`RUNTIME_CONFIG` ist eine absolute, vom Operator kontrollierte gemeinsame
Runtime-Konfiguration. Der direkte Einstieg `engvoyext_proc` erhält seinen
Standard 127.0.0.1:9903, die ausdrückliche Composite-Auswahl und die nötige
Operator-Regel-/Konfigurationseingabe. Siehe den
[gemeinsamen Envoy-Leitfaden](../engvoyext_proc/README.de.md) und das
[Composite-Template](../../connectors/envoy/config/envoy-ext-authz-composite.yaml.in).

Für private HTTP-Autorisierung ausdrücklich
`ENGVOYEXT_PROC_AUTHZ_TRANSPORT=http` und einen freien absoluten
`ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET` wählen. Das
[HTTP-Template](../../connectors/envoy/config/envoy-http-ext-authz-composite.yaml.in)
behält den gRPC-Response-Observer. Die HTTP-Verbindung verlangt Linux, einen
eigenen kanonischen 0700-Elternordner, einen 0600-Socket und dieselbe echte
Kernel-UID/GID für Envoy und Dienst; es gibt keinen TCP-Fallback. HTTP bietet
keinen gRPC-Authorization.Check-Dienst. Der gemeinsame Leitfaden beschreibt
Framing, festen Hostkontext, bewachte Übergabe, Blockierungsstatus-Wiederherstellung
und verbleibende RPC-Vertrauensgrenzen.

## Ownership und Grenzen

Die Anwendung teilt nativen Start, einen Owner, Registry-Zulassung/-Ablauf,
ursprüngliche Transaktionsübergabe, typisierte Fehler und geordnetes
SIGTERM-/SIGINT-Herunterfahren. Bisherige Standards bleiben erhalten:
4 MiB gRPC-Nachrichtenlimit, 64 aktive Streams (höchstens 128), 30 Sekunden
Empfangs-Leerlaufgrenze und 300 Sekunden Stream-Lebensdauer. Operator-Overrides
verwenden denselben Parser und dieselben Grenzen wie der gemeinsame Einstieg.

Die Anwendung reicht die aufgelösten nativen SDK-Laufzeitpfade als Metadaten
an das dünne Programm weiter; dieses setzt seinen eigenen finalen ELF-rpath.
Es entsteht keine zusätzliche direkte SDK-Abhängigkeit oder andere Prüfstrecke.

Startup-/CLI-Tests und echte Hostvalidierung bleiben getrennte Belegebenen.
Gewähltes SDK ist 3.0.19; der bestehende Mindest-SDK-Vertrag bleibt unverändert.
Vollständige HTTP-ext_authz-Abnahme, experimentelle dynamische Module, vollständige
Protokoll-/Versions-/Konfigurations-/Fehler-/Fuzz-/Mutations-/Last-/Worker-/
Multicore-/Hard-Hang-Abnahme und die Gesamtmigration bleiben erforderlich.

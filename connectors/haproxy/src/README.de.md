# Erhaltene C-Referenzquellen für HAProxy

**Sprache:** [English](README.md) | Deutsch

`haproxy_modsecurity_binding.h` / `.c` erhalten die gemeinsamen Verträge für
native Transaktionen, Request-/Response-Body, Intervention, Fehler und Cleanup.
`haproxy_modsecurity_mapper.h` / `.c` erhalten das geprüfte Host-Metadatenmapping.
Generische und explizite Profileinstiege wählen beziehungsweise verlangen
`haproxy-htx`; entfernte SPOP-Namen haben keinen Alias. Die endliche
SPOP-Request-Autorisierungs-API und transportspezifische Agent-/Backendquellen sind entfernt.

HTX-Bodygrenzen bleiben ausschließlich Eigentum von libModSecurity. Ursprünglicher
Owner, EOS, Zähler, native Fehler und Cleanup bleiben erhalten. Direkte HTX-
Transaktionen übergeben nicht an einen Response-Companion. Generische MRC1-Verträge
und erhaltene Companion-Referenzprüfungen sind vom aktiven WAF-Pfad getrennt.

`make -C connectors/haproxy build-modsecurity-binding` bleibt ein expliziter
C-Referenzarchiv-Build. `self-test-modsecurity-binding` und
`self-test-modsecurity-binding-crs` delegieren an den erhaltenen Framework-
Binding-Treiber mit explizitem Checkout und Revision, `ON_DEMAND_TESTS=1` und
externer Ausgabe; die CRS-Variante verlangt zusätzlich `MODSECURITY_RULE_PREAMBLE_FILE`.
Bestehende SDK-API- und optionale Rule-ID-Probes bleiben unverändert. Rule-ID-Listen
beweisen nicht die kausal disruptive Regel.

Der aktive Hostbuild nutzt stattdessen die [Rust-HTX-DirectEngine/native-SDK-WAF](../../../modsecurity-connectors/haproxy/README.de.md).
[Der Connector-Leitfaden](../README.de.md) nennt die echten Einstiege und
Beleggrenzen. Die Quellentfernung liefert keine Compiler- oder Hostlaufzeitabnahme.

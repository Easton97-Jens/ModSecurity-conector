# Gepatchte native lighttpd-Beispiele

**Sprache:** [English](README.md) | Deutsch

Die Layouts unter [patched](patched/) konfigurieren das native
`mod_msconnector.so` mit einem passenden gepatchten lighttpd-Core.
[off](patched/off/lighttpd.conf), [safe](patched/safe/lighttpd.conf),
[strict](patched/strict/lighttpd.conf) und
[all](patched/all/lighttpd.conf) sind Ausgangspunkte. Core und Modul
müssen ABI-passend sein; lokale Pfade, Regeln und Listener vor dem Laden
der Konfiguration anpassen.

Mit [`build-lighttpd-patched-host`](../../connectors/lighttpd/README.de.md)
bauen. Eine Konfigurationsprüfung belegt nur das Laden. Laufzeitverhalten
anhand des [lighttpd-Guides](../../docs/connectors/lighttpd.de.md) und
aktueller Laufartefakte prüfen.

# Nativer lighttpd-Connector

**Sprache:** [English](README.md) | Deutsch

Die verbleibende Integration baut das C-Modul
[`module/mod_msconnector.c`](module/mod_msconnector.c) mit dem passenden
gepatchten lighttpd-Core. Der Patch stellt ausgeliehene Request- und
HTTP/1.1-Identity-Response-Entity-Hooks bereit. Das Modul bildet Hostdaten
über [`src/lighttpd_modsecurity_mapper.c`](src/lighttpd_modsecurity_mapper.c)
und Common Runtime auf libModSecurity ab.

`make -C connectors/lighttpd build-lighttpd-patched-host` benötigt einen
externen `BUILD_ROOT` und die gewählten lighttpd/libModSecurity-Build-Eingaben.
`check-lighttpd-patched-host` prüft das bereitgestellte Binary, das passende
Modul und das Laden der Konfiguration. Build oder Konfigurationsprüfung sind
noch kein P1–P4-Laufzeitnachweis. Der native Runtime-Smoke ist ein getrennt
freigegebener Hosttest; vor Verhaltensannahmen den
[lighttpd-Guide](../../docs/connectors/lighttpd.de.md) und die
[Capability-Deklaration](capabilities.json) lesen.

Das Modul ist repository-eigen. Die Hostherkunft steht in
[ORIGIN](ORIGIN.de.md) und im [Versionsvertrag](lighttpd-version.contract).

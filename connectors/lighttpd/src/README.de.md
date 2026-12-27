# Nativer lighttpd-Mapper

**Sprache:** [English](README.md) | Deutsch

`lighttpd_modsecurity_mapper.c/.h` bildet native lighttpd-Request- und
-Response-Daten auf Common Runtime ab. Modul-Lifecycle und Host-Hooks stehen
in [`../module/mod_msconnector.c`](../module/mod_msconnector.c).
[`../build/build_module.sh`](../build/build_module.sh) kompiliert den
Mapper mit dem Modul gegen passende Host-Header.

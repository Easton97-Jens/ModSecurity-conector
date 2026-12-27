# lighttpd native mapper

**Language:** English | [Deutsch](README.de.md)

`lighttpd_modsecurity_mapper.c/.h` maps native lighttpd request and
response data to Common Runtime. The module lifecycle and host hooks are
in [`../module/mod_msconnector.c`](../module/mod_msconnector.c).
[`../build/build_module.sh`](../build/build_module.sh) compiles the mapper
with the module against matching host headers.

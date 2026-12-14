# NGINX opt-in Phase-4 streaming only / Nur streamende Phase 4

## English

An inherited NGINX flag (`modsecurity_phase4_streaming_only`) defaults to `off`. With `on`, approved P3 headers are released without selecting the special precommit P4 path for small local responses. P1–P3, P4 inspection, and configured late policy are unchanged. Strict may terminate a committed response, but cannot retract bytes. This is native NGINX only and does not change framework pins or CI.

Checks: C17 syntax checks with `-Werror` against NGINX 1.28.0 and libModSecurity `1925753` headers, and a standalone C harness calling the exact extracted header-release function for default local, opt-in local and proxied cases, passed. No linked NGINX run, wire checks, or repository CI has been performed locally.

## Deutsch

Die geerbte Einstellung `modsecurity_phase4_streaming_only` ist standardmäßig `off`. Mit `on` werden freigegebene P3-Header ohne den besonderen P4-Vorabpfad für kleine lokale Antworten ausgegeben. P1–P3, P4-Prüfung und konfigurierte Spätreaktion bleiben gleich. Strict kann eine begonnene Antwort abbrechen, aber keine Bytes zurückholen. Nur natives NGINX; keine Änderung an Framework-Pins oder CI.

Geprüft: C17-Syntax mit `-Werror` gegen Header von NGINX 1.28.0 und libModSecurity `1925753` sowie eigenständiger C-Test der extrahierten Header-Funktion für den lokalen Standardfall, lokale Aktivierung und Proxy-Ausgabe. Kein gelinkter NGINX-Lauf, Netztest oder Repository-CI lokal erfolgt.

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

## Phase-4-Ergebnis je Antworttyp

Eine Regel wie `phase:4,deny,status:403` kann den Status nur ändern, solange
noch kein Teil der Antwort weitergegeben wurde. Die Connectoren können
unterschiedlich lange warten. Dieselbe Regel kann deshalb je Host ein anderes
sichtbares Ergebnis haben. Vergleiche denselben Abschnitt in der README für
[Apache](../apache/README.de.md#phase-4-ergebnis-je-antworttyp),
[NGINX](../nginx/README.de.md#phase-4-ergebnis-je-antworttyp) und
[HAProxy](../haproxy/README.de.md#phase-4-ergebnis-je-antworttyp).

Die Tabelle gilt für HTTP/1.1-Antworten eines Backends über `mod_proxy`. Das
Ergebnis hängt von `server.stream-response-body` ab.

| `server.stream-response-body` | `off` und `safe` | `strict` |
| --- | --- | --- |
| `0` (lighttpd-Standard) | `403` | `403` |
| `1`, Antwortende vor dem Senden der Header erreicht | `403` | `403` |
| `1`, Header bereits gesendet | Vollständige Antwort mit ursprünglichem Status; der Treffer wird protokolliert | Die Verbindung wird geschlossen, die Antwort ist unvollständig |

Mit `1` kann eine kleine Antwort in beide unteren Zeilen fallen. Setze `0`,
wenn ein Phase-4-Treffer ein `403` erzeugen muss.

## Redirect-Regeln

Eine Regel mit `redirect:` leitet unter lighttpd nicht um. Das Modul antwortet
mit `403` und sendet keinen `Location`-Header; die Anfrage bleibt blockiert.
Siehe den Eintrag `redirect` in der
[Capability-Deklaration](capabilities.json).

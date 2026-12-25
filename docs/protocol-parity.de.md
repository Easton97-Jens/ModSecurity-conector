# Unterstützung für HTTP/2 und HTTP/3

**Sprache:** [English](protocol-parity.md) | Deutsch

Diese Seite zeigt, welche Client-Protokolle jeder Connector prüft, was der
Build dafür braucht und was nicht getestet wurde. Das Verhalten von Phase 4
beschreibt
[Was der Client sieht, wenn eine Phase-4-Regel anschlägt](phase4-response-result.de.md).

## Unterstützung je Connector

| Protokoll zum Client | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| HTTP/1.1 | Unterstützt | Unterstützt | Unterstützt | Unterstützt |
| HTTP/2 über TLS (ALPN) | Unterstützt | Unterstützt | Unterstützt | Unterstützt, mit einer Build-Option |
| HTTP/2 ohne TLS (h2c, Prior Knowledge) | Unterstützt | Unterstützt | Unterstützt | Unterstützt |
| HTTP/3 | Der Host kennt kein HTTP/3 | Unterstützt | Unterstützt | Der Host kennt kein HTTP/3 |

„Unterstützt“ heißt: Die Phasen 1 bis 4, Sperren, Weiterleiten und die späte
Aktion wurden mit diesem Protokoll auf einem laufenden Host getestet.

## Voraussetzungen für den Build

| Host | HTTP/2 | HTTP/3 |
| --- | --- | --- |
| Apache | `mod_http2`; über TLS zusätzlich `mod_ssl` | Nicht verfügbar |
| NGINX | `--with-http_v2_module`; über TLS zusätzlich `--with-http_ssl_module` | `--with-http_v3_module` und eine TLS-Bibliothek mit QUIC-Unterstützung, zum Beispiel OpenSSL ab 3.5 |
| HAProxy | Im Overlay-Build immer enthalten, mit und ohne TLS | Das Overlay mit `HAPROXY_HTX_QUIC=1` bauen; braucht die QUIC-API von OpenSSL ab 3.5 |
| lighttpd | `mod_h2` neben `mod_msconnector`; fehlt es, schaltet lighttpd HTTP/2 ohne Fehlermeldung ab. Für TLS mit `LIGHTTPD_PATCHED_OPENSSL=1` bauen und `mod_openssl` laden | Nicht verfügbar |

## Verhalten bei mehreren Anfragen auf einer Verbindung

- Jede Anfrage hat ihre eigene ModSecurity-Transaktion. Anfragen auf derselben
  Verbindung teilen keinen Zustand.
- Eine abgebrochene Antwort setzt nur ihren eigenen Stream zurück. Andere
  Anfragen auf der Verbindung laufen weiter.
- Regeln sehen das Protokoll des Clients als `HTTP/2.0` oder `HTTP/3.0`.

## Nicht abgedeckt

- HTTP/2 oder HTTP/3 zwischen Host und Backend
- `Alt-Svc`, 0-RTT, Verbindungsmigration und WebTransport
- Lasttests mit vielen gleichzeitigen Streams

Der frühere Inhalt dieser Seite, ein datiertes Arbeitsprotokoll von 2026-08 bis
2026-11, steht in der Git-Historie dieser Datei.

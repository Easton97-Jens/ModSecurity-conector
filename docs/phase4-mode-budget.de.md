# Zuständigkeit für Body-Limits und Phase-4-Modus

**Sprache:** [English](phase4-mode-budget.md) | Deutsch

## Zuständigkeit

Request-Inspektionslimit und Aktion gehören zu `SecRequestBodyLimit` und
`SecRequestBodyLimitAction`; das eigenständige native `SecRequestBodyNoFilesLimit`
gilt zusätzlich für Request-Daten ohne Datei-Uploads. Response-Inspektionslimit
und Aktion gehören zu `SecResponseBodyLimit` und `SecResponseBodyLimitAction`.
Der Connector darf keinen Body-Limitdefault bereitstellen, Werte aus Regeltext
ermitteln, Direktiven einschleusen, Reject/ProcessPartial wählen oder vor der
Engine einen Body kürzen. Ausgelassene Direktiven behalten native
libModSecurity-Semantik.

| Gegenstand | Eigentümer | Verhalten |
| --- | --- | --- |
| P2-/P4-Inspektion und Limitaktionen | libModSecurity | Native Direktiven, Ergebnisse und Interventionen bestimmen die Inspektion. DetectionOnly behält die tatsächliche Engine-Semantik. |
| Access und Response-MIME-Geltungsbereich | libModSecurity | `SecRequestBodyAccess`, `SecResponseBodyAccess` und Response-MIME-Direktiven bleiben native Konfiguration. |
| Eingabe und Phasenabschluss | Connector | Vollständige gültige Chunks anbieten, native Ergebnisse bei jedem Append erfassen, disruptive Ergebnisse bis EOS erhalten und jede Phase einmal abschließen. |
| Späte P4-Behandlung | Connector/Host | `off`, `safe`, `strict` wählen unterstützte Host-Interventionsbehandlung, niemals Bodygröße oder Limitaktion. |
| Sicherheit | Connector/Host | Geprüfte Arithmetik, gültige Pointer, begrenzte einzelne Frames/Nachrichten, Descriptoren, Dateibereiche, Metadaten, Timeouts und begrenzten Arbeitsspeicher erhalten. |

## Rückhalt der Antwort

Phase 4 läuft am Ende einer Antwort. Der Status lässt sich aber nur ändern, solange der
Client noch nichts erhalten hat. Mit `safe` und `strict` hält ein Connector deshalb die
Header und bis zu 64 KiB des Bodys zurück, bis Phase 4 entschieden hat. Die gemeinsame
Grenze ist `MSCONNECTOR_PHASE4_HOLD_BYTES` in
`common/include/msconnector/phase4_hold.h`. Sie begrenzt die Auslieferung, nicht die
Prüfung: Die Engine erhält weiterhin jedes Byte, und `SecResponseBodyLimit` bleibt die
einzige Prüfgrenze.

| Antwort | `off` | `safe` | `strict` |
| --- | --- | --- | --- |
| Endet innerhalb von 64 KiB | Native Behandlung | Status oder Weiterleitung der Regel | Status oder Weiterleitung der Regel |
| Länger als 64 KiB | Native Behandlung | Wird ausgeliefert, der Treffer wird nur protokolliert | Die Verbindung endet vor dem Ende der Antwort |
| `text/event-stream`, `application/grpc` | Native Behandlung | Wie eine längere Antwort | Wie eine längere Antwort |
| Engine meldet `Reject` für das Body-Limit | Native Behandlung | Status innerhalb des Rückhalts, sonst endet die Verbindung | Status innerhalb des Rückhalts, sonst endet die Verbindung |

Ein angekündigter `Content-Length` über 64 KiB gibt die Antwort mit ihren ersten
Bodydaten frei. In `strict` hält der Connector die letzten Daten einer längeren Antwort
zurück, bis Phase 4 entschieden hat. So erkennt der Client die Antwort als unvollständig.

Folgen für den Betrieb:

- Eine Antwort bis 64 KiB, die die Anwendung langsam sendet, kommt erst an ihrem Ende und
  dann vollständig an. Für einen Pfad, der seine Teilausgabe früher braucht, `off`
  verwenden.
- Bricht die Anwendung eine zurückgehaltene Antwort ab, erhält der Client einen
  Fehlerstatus statt eines abgeschnittenen `200`.
- Jede wartende Antwort braucht bis zu 64 KiB Arbeitsspeicher.

| Connector | Rückhalt |
| --- | --- |
| Apache | ja |
| NGINX | ja, außer wo `modsecurity_phase4_streaming_only on` gesetzt ist |
| lighttpd gepatcht | ja |
| lighttpd Stock-Sidecar | ja; eine Antwort ohne `Content-Length` und ohne Chunk-Framing endet mit der Verbindung, deshalb erkennt ein Client dort einen Abbruch in `strict` nicht |
| HAProxy, Envoy, Traefik | noch nicht; ein Phase-4-Treffer folgt der späten Behandlung, sobald die Antwort begonnen hat |

## Entfernte Konfiguration

`request_body_limit`, `body_limit_action`, `modsecurity_request_body_limit`,
`modsecurity_body_limit_action`, HAProxy `request-body-limit`, Envoy
`max_request_body_bytes` und Traefik `maxRequestBodyBytes` entfernen.
Die zuvor entfernten Response-Optionen bleiben entfernt: `response_body_limit`,
`modsecurity_response_body_limit`, `modsecurity_phase4_body_limit`, HAProxy
`response-body-limit` und Envoy `max_response_body_bytes`. Entfernte Optionen
lassen die Konfiguration fehlschlagen, statt still ignoriert zu werden.
Es gibt keine kumulative Connector-Größenoption als Ersatz. Betreiber verwenden
ihre normale Engine-Regelkonfiguration; kein zusätzliches Connector-Limit ist
erforderlich.

## Arbeitsspeicher und Transport

Ein inkrementeller Arbeitspuffer wird bis EOS wiederverwendet; seine Kapazität
bestimmt nicht die erlaubte Gesamtbodygröße. NGINX-Dateieingabe behält
Descriptor-, Regular-file-, Bereichs- und geprüfte Lesevalidierung. MRC1 verwendet
einzelne 32-KiB-Body-Chunks und 64-KiB-Frames; Traefik-UDS und Envoy-gRPC behalten
Nachrichtenkontrollen. Header-/Eventmetadaten, Korrelationsregister und
Inaktivitäts-/Lebensdauertimeouts bleiben begrenzt. Private Dateipufferung erlaubt
dem Stock-lighttpd-Sidecar inkrementelle Inspektion und hält das Upstream-Replay
bis zum nativen P2-Allow zurück. Datenträgerfehler bleiben technische Fehler und
wählen kein Inspektionspräfix und keine Limitaktion.

Bei Requests bedeutet `bytes_inspected=0` unbekannt/unbelegt; gespeicherte Bytes
belegen keine Inspektion. Bei Responses zählt es der Engine angebotene Bytes,
nicht das native ProcessPartial-Präfix. Response-Beobachtungen verwenden
`uint64_t` und sättigen bei `UINT64_MAX`; sie erzeugen auf 32-Bit-Hosts keine
zusätzliche `SIZE_MAX`- oder etwa 4-GiB-Auslieferungsgrenze, auch nicht für
nicht inspizierte Responses. Native Chunk-Längen bleiben `size_t`;
Request-Arithmetik, Pointer-/Dateiprüfungen und Ressourcenkontrollen bleiben
geprüft. Der Append-Rückgabewert 0 ist operationsspezifisch und darf bei gültigem
nativem ProcessPartial nicht als Allokations- oder Dateifehler gemeldet werden.
Natives Request-Reject kann während Append HTTP 403 liefern; ein anderer nativer
Pfad kann 413 liefern. Der Connector erhält das tatsächliche Ergebnis bis EOS.

## Aktive Gesamtbody-Einschränkungen

Für Autorisierungsprofile mit begrenzten Hostpuffern wird keine vollständige
Entfernung behauptet. Diese Grenzen bleiben von nativer Engine-Policy getrennt
und werden nicht als Arbeitspufferkapazität umbenannt:

| Aktiver Pfad | Tatsächlicher Wirkungsbereich | Einschränkung |
| --- | --- | --- |
| Envoy-ext_authz-Request-Autorisierung | Host-`max_request_bytes` ausgewählter Templates (4096 oder 33 Byte) | Ein begrenztes vollständiges Request-Sample erreicht die Autorisierung; ein Response-Observer macht die Request-Eingabe nicht inkrementell. |
| Traefik-forwardAuth-Request-Autorisierung | Host-`maxBodySize` ausgewählter Templates (4096 oder 33 Byte) | Der Host puffert den weitergeleiteten Request-Body; der Observer beseitigt diese Request-Grenze nicht. |
| Composite-Traefik-Autorisierungsantwort | Host-`maxResponseBodySize=32768` | Begrenzt die Autorisierungsantwort, nicht den Response-Body der Upstream-Anwendung. |
| HAProxy-SPOE-/SPOP-Request-Sample | Eine begrenzte Protokollnachricht mit `req.body` | Ein unvollständiges Sample belegt keine vollständige P2-Inspektion; natives HTX ist ein separates Profil. |

Die nativen Streamingprofile übernehmen diese Autorisierungsgrenzen nicht.
Envoy-ext_authz-Templates verwenden `allow_partial_message: false`; ausdrücklich
partielle oder mehrdeutige `x-envoy-auth-partial-body`-Metadaten werden vor dem
Öffnen der nativen Transaktion abgelehnt. Das prüft Transportvollständigkeit,
keine Connector-Inspektionsgröße oder -Aktion. Die Host-Sample-Grenze bleibt eine
offene Einschränkung.
Im Composite-Profil bleibt eine Buffer-Ablehnung vor der Autorisierung nur mit
interner Host-Provenienz 413; sie erzeugt keine native Entscheidung und kein EOS.
Ein Wechsel von Autorisierung zu nativem Streaming würde den Hostvertrag ändern
und benötigt eigene Nachweise. Unabhängige Host-Requestgrößenkontrollen wie
lighttpd `server.max-request-size` bleiben Hostkonfiguration.

## Nachweise

Inspection-Fixtures wählen native Limits/Aktionen einschließlich des
Request-No-files-Limits ausdrücklich; Helper liefern keine impliziten Defaults.
HAProxy-Samples nutzen `req.body_size` und `http_version=req.ver`; unvollständige
oder widersprüchliche Samples scheitern vor Enginezulassung. Unbekanntes/chunked
Framing und ungerahmtes HTTP/2 bleiben auf dieser Sampleroute nicht unterstützt;
natives HTX bietet Streaming. Apache erhält natives Response-Reject bei Append.
Der unterstützte API-Vertrag verlangt für dessen Klassifizierung ein akzeptiertes P4-Append vor EOS, `disruptive=1`,
Status 403, eine rohe NULL-Redirect-URL und keine Regel-ID; Logprosa ist kein
Signal. `ProcessPartial`, eine Regelintervention bei EOS und ein Enginefehler
bleiben getrennt. Nach vorherigem FLUSH-/Body-Commit versiegelt Apache die
Ausgabe und bricht in jedem Modus einschließlich Safe ab; nativer Status und
erste Ursache bleiben erhalten, ohne eine zweite HTTP-Antwort zu behaupten.
Nur eine gesunde, abgeschlossene und bereits committete P4-Regelintervention
qualifiziert sich für die Ausnahme optionaler Ereignisse im
[gemeinsamen Transaktionsvertrag](../common/docs/transaction-phase-contract.de.md#optionale-späte-safe-regelereignisse).

Builds und Komponentencontracts belegen keine vollständige gehostete
HTTP/1–HTTP/3-, Buffer-Ownership- oder Late-Abort-Abnahme. Die
[Matrix der zehn Profile](body-inspection-review-matrix.de.md) beschreibt die
Routengrenzen; aktuelle Ergebnisse stehen im
[aktuellen Abschluss von PR #382](https://github.com/Easton97-Jens/ModSecurity-conector/blob/48c4672dc07458411288570515bb8357f1e9e581/docs/pr-382-merge-readiness.de.md).

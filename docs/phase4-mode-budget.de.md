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

## Entfernte Konfiguration

Die entfernten Bodygrößenoptionen von Common Runtime, nativen Direktiven und
HAProxy-Filter bleiben ungültig. Betreiber konfigurieren Inspektionsgrenzen und
Aktionen in libModSecurity; ein kumulatives Connector-Ersatzlimit ist nicht nötig.

## Arbeitsspeicher und Transport

Ein inkrementeller Arbeitspuffer wird bis EOS wiederverwendet; seine Kapazität
bestimmt nicht die erlaubte Gesamtbodygröße. NGINX-Dateieingabe behält
Descriptor-, Regular-file-, Bereichs- und geprüfte Lesevalidierung. Einzelne Body-Chunks, Metadaten und Arbeitspuffer bleiben begrenzt.
Diese Ressourcenregeln wählen weder ein Engine-Inspektionspräfix noch eine Aktion.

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

## Native Hostgrenzen

Unabhängige Hostgrenzen für Requestgrößen wie lighttpd
server.max-request-size bleiben Hostkonfiguration. Sie sind von den
Inspektionsgrenzen der libModSecurity getrennt und benötigen profilspezifische
Validierung.

## Nachweise

Inspection-Fixtures wählen native Limits/Aktionen einschließlich des
Request-No-files-Limits ausdrücklich; Helper liefern keine impliziten Defaults.
Apache erhält natives Response-Reject bei Append.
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
[Matrix der nativen Profile](body-inspection-review-matrix.de.md) beschreibt die
Routengrenzen; aktuelle Ergebnisse stehen im
[aktuellen Abschluss von PR #382](https://github.com/Easton97-Jens/ModSecurity-conector/blob/48c4672dc07458411288570515bb8357f1e9e581/docs/pr-382-merge-readiness.de.md).

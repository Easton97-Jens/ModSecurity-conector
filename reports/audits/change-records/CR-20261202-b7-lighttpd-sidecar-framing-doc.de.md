# Change Record: CR-20261202-b7-lighttpd-sidecar-framing-doc

**Sprache:** [English](CR-20261202-b7-lighttpd-sidecar-framing-doc.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-b7-lighttpd-sidecar-framing-doc |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Review-Punkt B7 verlangte, chunked Backend-Antworten im lighttpd-Stock-Sidecar
zu unterstützen oder die Grenze in den Beispielen deutlich zu nennen. Seit #472
nutzt der Sidecar den Common-`Content-Length`-Parser (B6) und leitet
close-delimited Antworten weiter. Chunked Transfer-Encoding schlägt weiterhin
fail-closed fehl. Der Connector-Leitfaden beschrieb das, der Beispielleitfaden,
dem Betreiber folgen, aber nicht.

## Akzeptanzkriterien

- `examples/lighttpd/README.md` und `.de.md` haben einen Abschnitt zum
  Framing des Stock-Sidecars, der Folgendes abdeckt:
  - nur Identity-Framing;
  - `400` für einen Client-Request mit `Transfer-Encoding` oder Upgrade;
  - `502` für eine Backend-Antwort mit `Transfer-Encoding: chunked`,
    Upgrade oder `101`;
  - den Hinweis, das private Backend auf Identity-Bodies einzustellen.
- Die Aussagen entsprechen `sidecar_exchange_request()` und
  `sidecar_read_final_response_headers()` in
  `connectors/lighttpd/stock_sidecar/stock_sidecar.c`.

## Implementierungsentscheidung und Begründung

Dokumentation statt chunked-Unterstützung. Ein chunked-Decoder im Sidecar
würde einen neuen Parser auf dem nicht vertrauenswürdigen Backend-Pfad
einführen und bräuchte eigenes Fuzzing und Host-Evidence. Das fail-closed-
Verhalten ist sicher, und die Dokumentation macht es dort sichtbar, wo
Betreiber das Backend konfigurieren.

## Geänderte Dateien

- `examples/lighttpd/README.md`
- `examples/lighttpd/README.de.md`
- `reports/audits/change-records/CR-20261202-b7-lighttpd-sidecar-framing-doc.md`
- `reports/audits/change-records/CR-20261202-b7-lighttpd-sidecar-framing-doc.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Quellprüfung von `stock_sidecar.c` (`failure_status = 502`, Request-Pfad `sidecar_write_error(..., 400, ...)`) | Aussagen bestätigt |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | bestanden |
| `ci/tools/new-change-record.py check`, `git diff --check` | bestanden |

## Security-Auswirkung

Keine auf das Verhalten. Dokumentiert eine bestehende fail-closed-Grenze.

## Runtime-Evidence

Keine erhoben; die Aussagen sind am Quellcode geprüft.

## Bekannte Einschränkungen

Chunked Backend-Antworten bleiben im Stock-Sidecar nicht unterstützt.

## Verbleibende Risiken

Ein Backend, das immer chunked kodiert, lässt sich ohne Umkonfiguration nicht
hinter dem Stock-Sidecar betreiben.

## Nicht ausgeführte Prüfungen mit Begründung

Kein Host-Lauf; die Änderung betrifft nur Dokumentation.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit geprüft. CI, Review und das
Quality Gate von SonarQube Cloud werden am Pull Request ausgelesen.

# Change Record: CR-20261130-b5-companion-exhaustion-diagnostics

**Sprache:** [English](CR-20261130-b5-companion-exhaustion-diagnostics.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-b5-companion-exhaustion-diagnostics |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `763757393d7ad60d4fc048bf5552a0821222d773` |

## Motivation und Problemstellung

Review-Punkt B5: Ist die Response-Companion-Registry voll, scheitert die
Übergabe mit `response companion registry capacity is exhausted`, und die
Anfrage wird fail-closed abgewiesen. Betreiber konnten diesen Zustand nicht
getrennt erkennen. Mit `use_error_log` schrieb der Autorisierungsdienst nur das
allgemeine `runtime_error=RUNTIME_UNAVAILABLE`, ohne gar nichts. Einen Zähler
gab es nicht. Nach Entscheidung des Nutzers kommt zuerst die Diagnose; die
Kapazitäten bleiben fest.

## Akzeptanzkriterien

- Jede abgewiesene Übergabe erhöht genau einen Registry-Zähler:
  `pending_limit_rejections` (64 ausstehende Übergaben) oder
  `total_limit_rejections` (alle 128 Plätze belegt).
- Eine eindeutige Zeile `msconnector warning: response companion capacity exhausted: …`
  erreicht `stderr` höchstens einmal pro Sekunde und Registry. Sie zeigt das
  Limit, ausstehende und belegte Plätze mit Kapazitäten, beide Zähler und die
  Zahl unterdrückter Zeilen. Sie enthält keine Request-Daten und kein Handle.
- `msconnector_runtime_response_companion_registry_stats()` liefert aktuelle
  Belegung, Kapazitäten und beide Zähler.
- Fehlercode `RUNTIME_UNAVAILABLE` und die bestehende Meldung bleiben
  unverändert.

## Implementierungsentscheidung und Begründung

- Zähler und Rate-Limit-Zustand liegen in der Registry und werden unter dem
  bestehenden Registry-Lock an der Abweisungsstelle aktualisiert. Die Zeile wird
  erst nach Freigabe des Locks geschrieben.
- Das Rate-Limit nutzt die monotone Uhr, die die Übergabe ohnehin liest, und
  erlaubt eine Zeile pro 1000 ms. `suppressed` meldet die zurückgehaltenen
  Zeilen.
- Die Zähler sind über die Log-Zeile und die Stats-Funktion zugänglich. Das
  JSONL-Event-Schema bleibt unverändert, weil das Framework es validiert. Ein
  JSONL-Eintrag oder ein Metrik-Endpunkt kann separat folgen.
- Konfigurierbare Kapazitäten wurden auf Entscheidung des Nutzers
  zurückgestellt. Die Registry nutzt festen, stabilen Speicher, und der
  MRC1-Transport betreibt einen Worker-Thread pro Companion-Verbindung.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.h`
- `common/runtime/msconnector_runtime.c`
- `common/docs/transaction-phase-contract.md`
- `common/docs/transaction-phase-contract.de.md`
- `reports/audits/change-records/CR-20261130-b5-companion-exhaustion-diagnostics.md`
- `reports/audits/change-records/CR-20261130-b5-companion-exhaustion-diagnostics.de.md`

## Ausgeführte Befehle

Run-ID `b5-companion-20261130`; libModSecurity `v3.0.17` mit gebündeltem PCRE2
aus dem Codex-Cache (mit `ldd` geprüft); Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Befehl | Ergebnis |
| --- | --- |
| gcc und clang, `-std=c17`/`-std=c23`, `-Wall -Wextra -Werror -c common/runtime/msconnector_runtime.c` | bestanden |
| Framework-`transaction_phase_runtime_companion_test.c`, run-private Kopie mit B5-Assertions, gegen diesen Stand | B5-Assertions bestanden (siehe unten); danach Abbruch an der bekannten Assertion `test_strict_profile_admission_is_fail_closed` |
| Unveränderter Test gegen master `48407429` | dieselbe Assertion schlägt an derselben Zeile fehl (Vorfehler, auch in #469 berichtet) |
| Beide Varianten ohne diesen einen Vorfehler-Aufruf | Basis: Exit 0, keine Warnzeile; Kandidat: Exit 0, `B5 pending stats ok`, `B5 total stats ok`, genau zwei Warnzeilen |
| `EngineResponseLimits.test_native_response_transport_precommit_release_and_reuse` (`ON_DEMAND_TESTS=1`) gegen diesen Stand | bestanden |
| `rtk make check-remaining-connectors-c-standards` | bestanden (c17, c23, c2y) |
| `rtk make check-common-security-contract check-common-sdk-contract` | bestanden |
| `run-active-tests.py --group common` | bestanden |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | bestanden |

Die B5-Assertions decken Folgendes ab:
- Die Abweisung am Pending-Limit und eine zweite Abweisung innerhalb einer
  Sekunde ergeben `pending_limit_rejections=2`, aber nur eine Zeile.
- Nach einer Pause von mehr als einer Sekunde ergeben 128 beanspruchte Sessions
  plus eine Übergabe `limit=total`, `occupied=128/128`,
  `total_limit_rejections=1` und `suppressed=1`.
- Die Stats melden die Belegung vor und nach dem Abbrechen der Sessions.

Beobachtete Zeilen:

```text
msconnector warning: response companion capacity exhausted: limit=pending pending=64/64 occupied=64/128 pending_limit_rejections=1 total_limit_rejections=0 suppressed=0
msconnector warning: response companion capacity exhausted: limit=total pending=0/64 occupied=128/128 pending_limit_rejections=2 total_limit_rejections=1 suppressed=1
```

## Security-Auswirkung

Die Zulassung bleibt fail-closed mit demselben Fehler. Die Log-Zeile enthält
nur Zählwerte und Kapazitäten. Das Rate-Limit verhindert, dass eine Überlast in
eine Flut von Log-Zeilen übergeht.

## Runtime-Evidence

Lokale Common-Runtime mit echter libModSecurity und echten
Companion-Übergaben und Claims, wie oben aufgeführt. Kein Host-Verkehr (Envoy
oder Traefik).

## Bekannte Einschränkungen

- Die Kapazitäten (64 ausstehend, 128 gesamt, 144 MRC1-Worker) sind unverändert
  und nicht konfigurierbar.
- Die Zähler gelten pro Registry und Prozess und beginnen beim Neustart wieder
  bei null.
- Die Warnung geht unabhängig von `use_error_log` nach `stderr`.

## Verbleibende Risiken

Anhaltend langsame Antworten können die feste Kapazität weiterhin erschöpfen.
Diese Änderung macht den Zustand sichtbar, verhindert ihn aber nicht.

## Nicht ausgeführte Prüfungen mit Begründung

- Die B5-Assertions sind noch nicht Teil des Framework-Tests. Das braucht eine
  Framework-Änderung, sobald diese Parent-API auf `master` ist.
- Kein Envoy- oder Traefik-Host-Verkehr; lokales Sonar ist auf Anweisung des
  Betreibers ausgesetzt.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft. CI,
Review und das Quality Gate von SonarQube Cloud werden am Pull Request
ausgelesen; dieser Record trifft dazu keine Aussage.

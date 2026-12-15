# Apache-Planung

**Sprache:** [English](TODO.md) | Deutsch

## Aktuelle Prüfung (15.12.2026)

Ausgewählte Kernroute: `native-httpd-module`. Die Prüfungsbasis ist Parent `506f8e06`
mit Framework `0bf377f8`. Der zentrale
[Readiness-Bericht](../../reports/current/readiness.de.md) ist die einzige
Quelle für das zuletzt validierte Kernergebnis. Ältere Smoke- und
Kompatibilitätsnotizen unten sind historische Teilnachweise.

Das gepinnte Framework enthält NGINX-PR #299 (Merge `adafdf0c`) mit
`h1-h2`-CI-Verdrahtung. Das Inventar umfasst 77 aktive Selektoren mit
100 Fällen sowie 1.156 zusätzliche Offline-Selektoren mit 2.644 Fällen.
Diese Katalogzahlen belegen keine Ausführung und keinen PASS.

Ausgeführte Tests (15.12.2026): Auf Parent `506f8e06` bestand der ausgewählte
HTTP/1-Kern 21/21 Fälle mit Framework-Kandidat `24b1af6e`; ein getrennter
HTTP/2-Hostlauf bestand 9/9 Fälle. Die CRS-CI-Zelle auf PR-Head `ec7d5722`
bestand ihren einen ausgewählten Fall. Sechs-Routen-Readiness, echte
Chunked-Phase-2-Nichtzustellung ans Backend und die Inspektion dekomprimierter
Antworten bleiben offen. Siehe den [ausführlichen Apache-Testbericht](../../reports/audits/change-records/CR-20261214-connector-todo-hold-refresh.de.md#apache).

Status: natives Apache-Modul; kanonisches Capability-Manifest vorhanden
Aktueller kanonischer No-CRS-Status: siehe [Readiness](../../reports/current/readiness.de.md).


## Request-Body-Hold-Richtlinienstatus (14.12.2026)

Die Request-Body-Hold-Richtlinie verlangt das Pre-Forward-Verdict-Gate, bevor
Apache-Blocking-Profile sie erfüllen. Das Gate existiert nur als Design in
`docs/connectors/apache-phase-gate-plan.de.md`; seine Implementierung und
Host-Verifikation ist die offene Connector-Lücke. Bis dahin erreichen
inspizierte Request-Buckets den konsumierenden Handler vor dem
Phase-2-Urteil.

Der Framework-Katalog und die Integrationsanleitung befinden sich in
`modules/ModSecurity-test-Framework/docs/catalog-and-cases.md` und
`modules/ModSecurity-test-Framework/docs/connector-integration.md`.

- Lizenzanforderungen vor dem Importieren oder Anpassen von Code prüfen.
- Den PoC-Autotools-/APXS-Helper auf einem Host mit installierten Apache-
  Entwicklungstools validieren.
- Capability-Flags für Request-Body, Response-Body, Audit-Log, Reload und
  benutzerdefinierte Transaction-ID definieren.
- Nur bewiesene Apache-spezifische Tests nach
  `modules/ModSecurity-test-Framework/tests/upstream/connector-specific/apache/`
  portieren.
- Jedes wiederverwendete Konzept als `connector-specific` oder
  `engine-specific` dokumentieren.
- Das minimale Smoke-Harness erst nach einem echten HTTP-`403`-PASS in einen
  Connector-spezifischen Regressionstest überführen.

## Coverage-/Runtime-Entscheidungsmatrix

Das eingecheckte `capabilities.json` ist der Source-Contract für die neue
Baseline. Es erfasst die nativen Phase-1- bis Phase-4-Pfade als
`implemented_not_asserted`; kein Wert wird zu `verified` hochgestuft, bis ein
aktuelles kanonisches Ergebnis unter `$EVIDENCE_ROOT/apache/<run-id>/` vorliegt.

- [x] Coverage-Entscheidungsmatrix geprüft.
- [x] Kein lokaler Testordner.
- [x] Externe Framework-Testpfade referenziert.
- [x] Legacy-`phase1_header_block`-Runtime-Smoke-Evidence dokumentiert.
- [x] Legacy-Ergebnis von `/src` `make test-no-crs` dokumentiert; es ist nicht
      die durch diesen Branch eingeführte kanonische No-CRS-Baseline.
- [ ] Aktueller PASS von `/src` `make test-with-crs` dokumentiert; das aktuelle
      Ergebnis ist FAIL, weil `action_status_401_phase1_block` 401 erwartete und
      403 beobachtete.
- [x] Aktueller PASS von `/src` With-CRS `crs_sqli_anomaly_block` dokumentiert.
- [ ] Phase-1-Runtime-Evidence für mehr als den aktuellen Smoke-Case
      dokumentiert.
- [ ] Phase-2-Request-Body-Runtime-Evidence dokumentiert.
- [ ] Phase-3-Response-Header-Runtime-Evidence dokumentiert.
- [ ] Phase-4-Response-Body-Runtime-Evidence dokumentiert.
- [ ] RESPONSE_BODY-Blockierung verifiziert.
- [ ] Audit-/Log-Evidence dokumentiert.
- [ ] Legitime Allow-Kontrolle dokumentiert; sie darf die eine zurückgehaltene
      ursprüngliche Brigade erst nach erstem EOS und Phase-4-Abschluss
      freigeben.
- [x] Connector-Status bleibt `partial`, bis die Matrix vollständig ist.
- [ ] `make no-crs-baseline-apache` erzeugt aktuelle kanonische Evidence.
- [ ] `make evidence-check-apache` validiert Schema, Claims, Layout, Events und
      Capability-Konsistenz für denselben Run.

## Kanonische Phase-4-Evidence

Der Source-Contract deklariert die Response-Body- und Late-Intervention-
Facetten als `implemented_not_asserted`, nicht als `verified`. Ein historischer
Smoke nur mit Status oder eine Source-Inspektion kann sie nicht hochstufen.

- [ ] `phase4_rule_observed` mit Regel `1100301` über den echten Apache-
      Output-Filter-Pfad aufzeichnen; eine sichtbare 200 ist für diese
      Beobachtung gültig.
- [ ] `phase4_deny_before_commit` nur aufzeichnen, wenn kein ursprüngliches
      Response-EOS oder Body-Byte freigegeben war und der Client den
      angeforderten Deny-Status erhält.
- [ ] Den Safe-Late-Case nur dann mit angefordertem `deny`, tatsächlichem
      `log_only`, unverändertem sichtbaren Status und Late-Intervention-
      Metadata aufzeichnen, wenn unabhängiger Commit-Nachweis bereits existiert;
      er ist kein normales All-Response-Gate-Verhalten.
- [ ] Den strikten späten Case nur mit tatsächlichem `abort_connection` und
      `connection_aborted=true` aufzeichnen.
- [ ] Separaten ursprünglichen Host-Status, angeforderten WAF-Status, sichtbaren
      Client-Status, angeforderte Aktion und tatsächliche Aktion in einem
      reinen Metadata-Event verifizieren.
- [ ] Einen nicht verfügbaren aktuellen Run als `NOT EXECUTED` beibehalten;
      niemals einen Regel-Match, ein Log-only-Ergebnis oder einen Abbruch in
      einen synthetischen 403-`PASS` umwandeln.
- [ ] `ci/runtime/lifecycle/run-apache-phase4-response-regression.sh` für den
      fokussierten H1/H2-Evidence-Platzhalter ausführen. Seine Existenz ist
      kein H1- oder H2-Pass-Claim.

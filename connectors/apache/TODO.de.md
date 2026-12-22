# Apache-Planung

**Sprache:** [English](TODO.md) | Deutsch

Status: natives Apache-Modul; kanonisches Capability-Manifest vorhanden
Kanonischer No-CRS-Status: `supported_not_verified` / `NOT EXECUTED`

Der Framework-Katalog und die Integrationsanleitung befinden sich in
`modules/ModSecurity-test-Framework/docs/catalog-and-cases.md` und
`modules/ModSecurity-test-Framework/docs/connector-integration.md`.

- [x] Lizenzanforderungen des importierten Codes: Apache-2.0, je Datei in
  [ORIGIN.de.md](ORIGIN.de.md) und `SOURCE_MAP.json` erfasst, Text in
  `licenses/apache/`. Jeden weiteren Import vor dem Anpassen prüfen.
- [x] Der Autotools-/APXS-Build funktioniert auf einem Host mit Apache-
  Entwicklungstools: am 22.12.2026 mit Apache 2.4.66 und libModSecurity 3.0.18
  materialisiert, konfiguriert und gebaut. Das belegt den Build, nicht das
  Runtime-Verhalten.
- [x] Capability-Flags für Request-Body, Response-Body und Transaction-ID sind
  in `capabilities.json` definiert.
- [ ] Für Audit-Log und Reload gibt es kein Capability-Flag. Der Flag-Katalog
  gehört dem Framework, das sie zuerst definieren muss.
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

# Arbeiten am nativen lighttpd-Connector

**Sprache:** [English](TODO.md) | Deutsch

- [x] Passenden gepatchten Host und nativen Modul-Build behalten.
- [x] Externes Sidecar und Bridge-Starter aus dem ausgewählten Produkt entfernen.
- [ ] Das Vier-Host-No-CRS-Inventar am gepatchten Host erneut qualifizieren
  und genaue Laufartefakte aufbewahren.
- [x] Den ausgewählten nativen With-CRS-Blockfall und seinen begrenzten Receipt beibehalten.
- [ ] Request- und Response-Body-Hooks, späte Aktionen und Transportgrenzen
  mit aktuellen Host-Nachweisen prüfen, bevor Capabilities hochgestuft werden.

Der Build allein ist für `no-crs-baseline-lighttpd` und `evidence-check-lighttpd`
weiterhin **NOT EXECUTED**. `capabilities.json` bleibt deklarativ; noch
nicht geprüfte Fähigkeiten sind `implemented_not_asserted`, nicht verifiziert.

Die Kennzeichnungen `link_verified`, `minimal_runtime_smoke` und
`partial_runtime_path` in `metadata.c` sind kein aktueller Host-Laufnachweis
für diese Änderung. Der Vier-Host-Lauf bleibt **NOT EXECUTED**.

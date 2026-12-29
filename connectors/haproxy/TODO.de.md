# Offene Arbeiten für HAProxy HTX

**Sprache:** [English](TODO.md) | Deutsch

Die einzige aktive Route ist `haproxy-htx`. Die SPOP/SPOA-Entfernung betrifft die
Quellen und liefert keine neue Hostabnahme. [README.de.md](README.de.md) beschreibt
den aktuellen Rust-DirectEngine-Build und den expliziten nativen Caller.

- [x] Transportspezifische SPOP/SPOA-Produktquellen und Betriebsbeispiele entfernen.
- [x] HTX-Profil ID3, gemeinsames Mapping, Body-Policy-Ownership und Lebenszyklusquellen erhalten.
- [x] Rust/native Engine für den aktiven Hostbuild wählen; kein Observer-only-WAF-Fallback.
- [ ] Integrierten Checkpoint mit aktuellen Quell-/Compiler- und exakten Hostbelegen prüfen.
- [ ] Anwendbare HTX-Original-/Konfigurations-/Versions-/Worker-/Reload-/Lastkriterien abschließen.
- [ ] Protokoll- und vollständige Profilabnahme abschließen; Strict-Abbruch und H2/H3 nicht ableiten.

[capabilities.json](capabilities.json) trennt Quellaussagen und Belegebenen.
Historische Quellidentitäten und alte Laufzeitzahlen bleiben in
[SOURCE_MAP.json](SOURCE_MAP.json), [ORIGIN.de.md](ORIGIN.de.md) und bestehenden Berichten.

# HAProxy-HTX-Connector

**Sprache:** [English](README.md) | Deutsch

Das einzige aktive HAProxy-Profil ist `haproxy-htx` (ID3). SPOP/SPOA-Agent,
Request-Dienst, transportspezifische Quellen und Beispiele sind entfernt.
ID4 bleibt reserviert; entfernte Namen wählen HTX nicht über einen Alias.

Der aktive Host enthält die [Rust-HTX-DirectEngine/native-SDK-WAF](../../modsecurity-connectors/haproxy/README.de.md).
Der native Standardbuilder wählt `native-htx,native-engine`; `--direct-engine`
bleibt als explizite Kompatibilitätsoption erhalten. Ein Response-Observer ohne
seine native Engine ist kein aktiver WAF-Build.

## Build- und Laufzeiteinstiege

Verwende den bestehenden externen `BUILD_ROOT`, die ausgewählten nativen
SDK-Header/Bibliotheken, Rust-Toolchain und Cargo-Home aus dem Rust-Connector-Leitfaden.
HAProxy-Quellbaum und Archiv müssen `htx-overlay/version-contract.json` entsprechen.
Der Ausgabepfad muss frisch, extern und unter `BUILD_ROOT` liegen.

```sh
make -C connectors/haproxy build-htx-overlay \
  PYTHON="$PYTHON" \
  HAPROXY_HTX_SOURCE_DIR="$HAPROXY_SOURCE" \
  HAPROXY_HTX_ARCHIVE="$HAPROXY_ARCHIVE" \
  HAPROXY_HTX_BUILD_DIR="$BUILD_ROOT/haproxy-rust-htx"
```

`build-starter` wählt denselben Rust/native-HTX-Build. `self-test` wählt
`test-htx-overlay`; keiner dieser Namen startet einen entfernten Agenten.
Ein fertiger nativer Build schreibt `build-review.json`. Ein echter Hostlauf
bleibt eine separate, explizite Aktion:

```sh
ON_DEMAND_TESTS=1 make -C connectors/haproxy runtime-smoke-haproxy-htx \
  PYTHON="$PYTHON" \
  HAPROXY_HTX_BUILD_REVIEW="$HAPROXY_HTX_BUILD_REVIEW" \
  HAPROXY_HTX_BUILD_REVIEW_SHA256="$HAPROXY_HTX_BUILD_REVIEW_SHA256" \
  MODSECURITY_VERSION="$MODSECURITY_VERSION" \
  CONNECTOR_TEST_OUTPUT_ROOT="$CONNECTOR_TEST_OUTPUT_ROOT"
```

Dies nutzt die unveränderte CLI `connector_native_tests.haproxy_direct_native`
mit ihren Build-Review-/SDK-/Quell-/Cleanup-Prüfungen. Expliziter Checkout und
Revision sowie Framework- und externe Ausgabeverträge gelten weiterhin.
Der Wrapper baut den Host nicht neu und ersetzt ihn nicht durch den entfernten Transport.

## Erhaltene Verträge und Referenzen

Ausschließlich libModSecurity besitzt Request-/Response-Inspektionsgrenzen und
Aktionen: `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`,
`SecRequestBodyLimitAction`, `SecResponseBodyLimit` und `SecResponseBodyLimitAction`.
Der Connector ergänzt weder Inspektionspräfix-Kürzung noch Policy-Fallback.
Geprüfte Zähler, geliehene Chunks, EOS, native Ownership, Mapping und Cleanup bleiben erhalten.

Gemeinsames C-Binding/Mapper und C-HTX-Overlay bleiben Referenzquellen.
`build-modsecurity-binding`, `self-test-modsecurity-binding` und
`self-test-modsecurity-binding-crs` sind explizite Referenzeinstiege, getrennt
vom Rust-WAF-Standardbuild. Generische MRC1-Verträge bleiben für ihre gemeinsamen
Nutzer erhalten und führen SPOP nicht wieder ein.

Quellverdrahtung, Mocks, Metadaten und Builds belegen ihre jeweilige Ebene.
Diese Entfernung liefert keinen neuen nativen Hostlauf, H2/H3, Reload/Last,
Strict-Abbruch oder vollständige Profilabnahme. Direct-HTX-Off/Safe und bestehende
Belege behalten ihre ursprünglichen Quellidentitäten. Historische SPOP-Belege
bleiben in [SOURCE_MAP.json](SOURCE_MAP.json), [ORIGIN.de.md](ORIGIN.de.md) und
bestehenden Berichten erhalten; sie werden nicht zu HTX-Ergebnissen.

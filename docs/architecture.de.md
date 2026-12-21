# Architektur

**Sprache:** [English](architecture.md) | Deutsch

## Überblick

Ein Connector sitzt zwischen einem Host (Proxy oder Webserver) und
libModSecurity. Er bildet Request- und Response-Daten des Hosts auf die Engine
ab, führt die Engine-Phasen in Reihenfolge aus und setzt die Intervention der
Engine in eine Host-Aktion um. Das Repository setzt das in Rust in drei
Schichten um:

| Schicht | Crate | Aufgabe |
| --- | --- | --- |
| Engine-Anbindung | `modsecurity-rs` | Sichere FFI zu libModSecurity ≥ 3.0.18: Handles für Engine, Regelsatz und Transaktion mit RAII, eine Sperre für prozessweiten Engine-Zustand und ein Mock-Backend in reinem Rust für Tests |
| Connector-neutraler Kern | `modsecurity-core` | Port der Common-C-Schicht, mit dem C-Verhalten als Portierungsvertrag. `common/` enthält die noch nicht vollständig portierten C-Einheiten (Runtime-Kern, MRC1-Transport und -Client, HTTP-Authorization-Service, JSONL-Event-Writer) als Vorlagen |
| Host-Connectoren | `modsecurity-connectors/*` | Ein Crate je Host-Integration: das Envoy-ext_proc-Gerüst (`engvoyext_proc`) und Gerüste für Apache, NGINX, HAProxy, lighttpd und Traefik. Die früheren C/Go-Connectoren in `connectors/` sind ihre Vorlagen; sie bauen nicht mehr |

## Connector-neutraler Kern

`modsecurity-core` enthält keinen hostspezifischen Code und linkt
libModSecurity nicht. Die Hauptbereiche:

- Konfiguration: Direktiven-Vokabular, Konfigurations-Parser und -Zusammenführung,
  Herkunfts- und Pfadrichtlinien, Limits;
- Mapping-Verträge: Request-/Response-Sichten, Header- und Body-Limits,
  Mapper-Verträge;
- Entscheidungen: Interventionen, Entscheidungsarten und -aktionen, Block-Status;
- Events: Event-Modell, JSON-Serialisierung, Redaktion, Integritäts-Hash,
  JSONL-Writer;
- Transaktionsvertrag: der gemeinsame P1–P4-Lebenszyklus
  ([ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.de.md)), die
  Korrelations-Registry und der Legacy-Phasenzustand;
- Engine-Hülle (`modsecurity_engine`): führt eine Transaktion über den Trait
  `Ops` durch die Phasen;
- Runtime (`runtime`): die Teile der früheren Runtime ohne native Anbindung,
  derzeit das MRC1-Response-Companion-Protokoll und der Client.

## Engine-Anbindung

`Ops` ist der Trait der Engine-Operationen der Engine-Hülle: Regeln anlegen,
Transaktion anlegen und verarbeiten, Intervention lesen, loggen.
Host-Connectoren sprechen direkt mit libModSecurity: Jedes Connector-Crate
implementiert `Ops` über `modsecurity-rs`. `modsecurity-core` bleibt so
unabhängig von der Engine und wird mit Mock-Implementierungen von `Ops`
getestet.

Eine `Transaction` leiht ihre `Engine`; Regeln können also nicht ersetzt und die
Engine nicht aufgeräumt werden, solange eine Transaktion lebt. libModSecurity
unterstützt eine Engine und einen Regelsatz, die sich viele Threads mit jeweils
eigenen Transaktionen teilen; die Connector-Crates folgen diesem Modell.

## Verhaltenserhalt

Jedes portierte Element nennt in seiner Dokumentation sein C-Vorbild.
Abweichungen von der C-Implementierung sind gewollt und in der Moduldoku
beschrieben; crate-weit gilt: Eingaben, die C an einem NUL-Byte still kürzen
würde, werden abgelehnt. Die Ports wurden mit Differentialtests gegen die
C-Implementierung des Stands `f6804b6f` verglichen (siehe
[Tests und Nachweise](testing-and-evidence.de.md)).

## Sicherheitsgrenzen

- Nativer Code: `modsecurity-rs` ist das einzige Crate, das C aufruft. Seine
  `unsafe`-Blöcke kapseln die libModSecurity-Aufrufe hinter sicheren Typen, die
  die nativen Handles besitzen. `modsecurity-core` ruft kein C auf; sein
  einziger `unsafe`-Block ist der volatile Schreibzugriff in
  `memory::secure_zero`, der Puffer mit sensiblen Daten löscht. Die
  Gerüst-Crates enthalten keinen Code.
- Eingaben: Parser prüfen Grenzen und schlagen geschlossen fehl. Eingaben, die
  C an einem NUL-Byte still kürzen würde, werden abgelehnt.
- Sensible Daten: Lognachrichten und Body-Ausschnitte laufen durch
  `log_sanitize` und `redaction`, bevor sie in ein Event gelangen.
- Offene Lücken: Das symlink-sichere Öffnen einer privaten Event-Datei und die
  MRC1-Prüfung der Peer-Credentials sind noch nicht portiert. Der Rust-Code
  schlägt dort geschlossen fehl: Er bietet keine solche Öffnungsfunktion an, und
  `Client::open` lehnt die Verbindung ab.
- Ausgaben: Builds und Tests schreiben außerhalb des Checkouts (`OUTPUT_ROOT`).

## Repository-Grenzen

Das Parent-Repository (dieser Checkout) verantwortet den Rust-Workspace, seine
CI und seine Dokumentation. Das Test-Framework ist das gepinnte Submodul
`modules/ModSecurity-test-Framework`, ein eigenes Repository mit eigener
Auslieferung; MRTS darin ist für Parent-Arbeit nur lesbar.

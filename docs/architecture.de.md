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
| Connector-neutraler Kern | `modsecurity-core` | Common-Verträge, JSONL-Events, MRC1-Client/-Server mit privatem Listener, generische Runtime mit Live-Companion-Sitzungen, Request-Autorisierung, begrenzter HTTP-Parser/TCP-Verbindungen und Loopback-Zulassung. CLI/Controller, Worker und Übernahme durch Dienste/Hosts bleiben offen |
| Host-Connectoren | `modsecurity-connectors/*` | Rust-Dienste und teilweise native Host-Adapter. NGINX besitzt echte Modulregistrierung/Filter mit begrenzten H1-Host-Nachweisen; Apache bleibt ein Gerüst. Die C-/Go-Connectoren in `connectors/` bleiben Verhaltensreferenzen; bisherige Build-Pfade müssen weiter migriert werden |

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
- Runtime (`runtime`): MRC1-Protokoll/-Client/-Server und generische Connector-Runtime
  mit Konfiguration, geordneten Phasen, Response-Commit, beobachteten Host-Aktionen,
  Abbruch, Finalisierung und begrenzter Live-Companion-Registry.
- Autorisierungspipeline: streamt P1/P2 über dieselbe Runtime, entfernt den
  beanspruchten privaten Binding-Token vor nativem P1 und übergibt nur erlaubte
  lebende Transaktionen an den Companion. Eine ungeschriebene/fehlgeschlagene
  Antwort nimmt die unbeanspruchte Capability zurück. Byteerhaltender HTTP-Head-
  Parser und deadline-begrenzter TCP-Adapter nutzen dieselbe Runtime. Loopback-
  Zulassung hält Reservierungen bis zum Ende der Socket-Verarbeitung;
  Controller/CLI und begrenzte Worker-Integration bleiben offen.
- Metadaten: URI-, Host- und HTTP-Versionsbytes erreichen die native Engine
  unverändert. Event-Query-Redaktion erfolgt vor JSON-Escaping. Temporäre
  FFI-C-Strings werden gelöscht.

## Engine-Anbindung

`Ops` ist der Trait der Engine-Operationen der Engine-Hülle: Regeln anlegen,
Transaktion anlegen und verarbeiten, Intervention lesen, loggen.
Host-Connectoren erreichen libModSecurity über die gemeinsame `native-engine`-
Anbindung und `modsecurity-rs`. `NativeOps` implementiert `Ops` und `RuntimeOps`;
dieselbe generische Runtime wird mit geskripteten Callbacks und mit der echten
Bibliothek getestet. Bestehende Adapter müssen die Runtime-Operationen noch
vollständig übernehmen; eine getestete Callback-API belegt keine vollständige
Host-Integration.

Eine `Transaction` leiht ihre `Engine`; Regeln können also nicht ersetzt und die
Engine nicht aufgeräumt werden, solange eine Transaktion lebt. libModSecurity
unterstützt eine Engine und einen Regelsatz, die sich viele Threads mit jeweils
eigenen Transaktionen teilen. Aktuelle externe Dienste halten native Handles
auf einem Besitzerthread. Eine nachgewiesene begrenzte Mehrkern-Worker-Architektur
bleibt erforderlich; allein aus dem Upstream-Beispiel folgt kein Durchsatz-
oder Send/Sync-Nachweis.

## Verhaltenserhalt

Jedes portierte Element nennt in seiner Dokumentation sein C-Vorbild.
Abweichungen von der C-Implementierung sind gewollt und in der Moduldoku
beschrieben; crate-weit gilt: Eingaben, die C an einem NUL-Byte still kürzen
würde, werden abgelehnt. Die Ports wurden mit Differentialtests gegen die
C-Implementierung des Stands `f6804b6f` verglichen (siehe
[Tests und Nachweise](testing-and-evidence.de.md)).
Der Runtime-Vergleich vom 2026-12-22 erhielt genau diese C-Revision und verglich
fünf Fälle mit echter Engine: Allow und P1–P4-Deny einschließlich Entscheidung,
Status, Regel-ID, Body-Zählern und Cleanup. Das qualifiziert nicht jedes Host-Profil.

## Sicherheitsgrenzen

- Nativer Code: `modsecurity-rs` besitzt die libModSecurity-FFI. Core erzwingt
  `#![forbid(unsafe_code)]` und verwendet `zeroize` für Speicherlöschung. Auch
  die Native-Bridge verbietet Unsafe-Code; ungeprüfte Send/Sync-Zusicherungen von
  `LoadedEngine` wurden entfernt. Offizielle NGINX-Bindings kapseln das nötige
  Host-ABI; Rc/self_cell je Worker halten Transaktionen bis zum Pool-Cleanup.
  Der [native NGINX-Leitfaden](../modsecurity-connectors/nginx/README.de.md)
  beschreibt Build-/Direktivenverträge und ausstehende Abnahmedimensionen.
- Eingaben: Parser prüfen Grenzen und schlagen geschlossen fehl. Eingaben, die
  C an einem NUL-Byte still kürzen würde, werden abgelehnt.
- Sensible Daten: Lognachrichten und Body-Ausschnitte laufen durch
  `log_sanitize` und `redaction`, bevor sie in ein Event gelangen.
- Companion-Besitz: Opake einmalig beanspruchbare Handles, Pending-/Gesamtgrenzen
  und TTL schützen lebende Transaktionen. Registry-Sperren umfassen Besitzmetadaten;
  native Callbacks und Cleanup laufen außerhalb. Session-Drop gibt die Reservierung
  nach nativem Cleanup frei. MRC1-Verbindungen prüfen Peer-Credentials und begrenzen
  I/O vollständiger Frames; der private Listener begrenzt aufgenommene Verbindungen
  und erhält ersetzte Pfade beim Cleanup. Diese APIs erzeugen keine Worker-Threads.
  Übernahme durch Dienste/Hosts und vollständige Host-Abnahme bleiben offen.
- Ausgaben: Builds und Tests schreiben außerhalb des Checkouts (`OUTPUT_ROOT`).

## Repository-Grenzen

Das Parent-Repository (dieser Checkout) verantwortet den Rust-Workspace, seine
CI und seine Dokumentation. Das Test-Framework ist das gepinnte Submodul
`modules/ModSecurity-test-Framework`, ein eigenes Repository mit eigener
Auslieferung; MRTS darin ist für Parent-Arbeit nur lesbar.

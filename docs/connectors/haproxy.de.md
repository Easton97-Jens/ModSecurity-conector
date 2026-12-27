# Nativer HAProxy-HTX-Connector

**Sprache:** [English](haproxy.md) | Deutsch

Das ausgewählte Profil `haproxy-htx` ist ein C-Filter, der direkt in einen
versionsgeprüften gepatchten HAProxy-Quellbaum einkompiliert wird. Der
repository-eigene Filter, das libModSecurity-Binding, der Mapper und
Common-Quellen werden von
[`htx-overlay/build-overlay.sh`](../../connectors/haproxy/htx-overlay/build-overlay.sh)
kopiert. Ein eigenständig laufender Connector-Dienst gehört nicht dazu.

## Build

Einen geprüften HAProxy-Quellbaum passend zu
[`version-contract.json`](../../connectors/haproxy/htx-overlay/version-contract.json),
passende libModSecurity-Header/-Bibliothek und einen externen `BUILD_ROOT`
wählen. Dann `make -C connectors/haproxy build-htx-overlay` ausführen. Das
Makefile baut das Binding-Archiv, prüft das Overlay und kompiliert den
gepatchten Host. `check-htx-overlay` prüft nur das Quell-Overlay ohne Traffic.

## Annahme der Request-URI

Der native HTX-Filter akzeptiert eine Request-URI mit bis zu `8192` Byte. Eine
längere URI erhält HTTP `414`, bevor der Filter den Request-Snapshot kopiert
oder eine native Transaktion startet. Die konfigurierte Event-Ausgabe erfasst
einen korrelierten Protokollfehler ohne die überlange URI. HAProxys eigene
Parser- und Puffergrenzen können eine Anfrage früher abweisen.

## Einbau

- `filter modsecurity-htx` im Frontend und vor `filter compression`
  deklarieren. Hinter dem Kompressionsfilter sähen die Regeln nur komprimierte
  Bytes. HAProxy startet deshalb nicht, wenn die Reihenfolge innerhalb eines
  Proxys falsch ist.
- `haproxy -c` lädt die Regeldatei und nennt Datei und Zeile eines Fehlers.
- `tune.bufsize`, die Einstellungen für den Request-Body und die Build-Option
  für HTTP/3 beschreibt die
  [README des Connectors](../../connectors/haproxy/README.de.md).

## Laufzeitgrenze

Der Filter führt Phase 1 bis 4 in HAProxy aus. Die
[Tabelle in der README](../../README.de.md#was-jeder-connector-kann) zeigt, was
an einem laufenden Server getestet wurde. Kompilierung, Link oder deklarierte
Capability sind noch kein P1–P4-Laufzeitergebnis. Aktuelle Hostartefakte müssen
Binary, Regeln, Status-/Aktionsbeobachtungen und Laufkennung belegen. Siehe
[Tests](../testing-and-evidence.de.md),
[Body-Inspection](../body-inspection-review-matrix.de.md) und
[Capabilities](../../connectors/haproxy/capabilities.json).

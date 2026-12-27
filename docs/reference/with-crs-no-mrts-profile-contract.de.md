# Vertrag für das native With-CRS/No-MRTS-Profil

**Sprache:** [English](with-crs-no-mrts-profile-contract.md) | Deutsch

## Umfang

Das Produkt enthält vier native C/C++-Connectoren: Apache, NGINX, HAProxy HTX
und gepatchtes lighttpd. Das aktuelle With-CRS/No-MRTS-CI-Profil qualifiziert
zwei Host-Routen: Apache und gepatchtes lighttpd. Seine aktive Matrix führt
auf beiden Hosts je einen ausgewählten CRS-Blockfall aus. Ein bestandener Lauf
gilt nur für diesen Fall, die gepinnte CRS-Regel und -Quelle sowie den exakten
Kandidaten-Commit.

NGINX und HAProxy HTX bleiben außerhalb dieses CRS-Gates, bis native
Host-Laufzeitbelege und strikte Profil-Receipts qualifiziert sind. Der frühere
HAProxy-SPOA/SPOP-Agentenpfad ist aus dem nativen Profil ausgeschlossen. Sein
Ergebnis wird HAProxy HTX nicht zugeschrieben.

## Identität und Belege

Jede qualifizierte Zelle bindet Kandidaten-Head, Base, Framework- und
MRTS-Revision, GitHub-Lauf und -Versuch, CRS-Quell-Commit und Regel-Hash. Die
Workflow-eigene Zell-ID lautet
crs-<github_run_id>-<github_run_attempt>-<connector>. Der ausgewählte Test
heißt crs_sqli_anomaly_block.

Apache nutzt die Summary und das JSONL-Ergebnis des ausgewählten Falls, den
seriellen Audit-Eintrag und den Cleanup-Receipt. Das Profil prüft HTTP 403 und
CRS-Regel 942270. Die Allow-Kontrolle bleibt für diese Quelle ausdrücklich
unbeobachtet. Gepatchtes lighttpd nutzt eine generische native
Laufzeitbeobachtung mit Allow 200, Block 403, Regel 942270, vollständigem
Cleanup und No-MRTS-Flags.

Der Producer schreibt functional-facts.json, profile-cell-receipt.json und
manifest.json in ein neues privates Zellverzeichnis. Das Aggregat akzeptiert
genau ein Apache- und ein lighttpd-Paket mit passenden Identitäten und Hashes.
Es schreibt aggregate.json, aggregate.md, aggregate.de.md, die
matrix-16-Dateien in JSON und Markdown sowie ein Manifest.

## Bedeutung des Ergebnisses

Das Aggregat enthält 16 Zeilen: vier native Connectoren mal vier
CRS/MRTS-Varianten. Der aktuelle Stand ist 2 bestanden, 4 blockiert und
10 nicht ausgeführt. Die ausgewählten Apache-/lighttpd-Zellen sind die
bestandenen Zeilen. NGINX und HAProxy HTX mit CRS/ohne MRTS bleiben bis zur
nativen Qualifikation blockiert; die lighttpd-Zeilen mit MRTS warten auf eine
ausführbare MRTS-Route. Nicht ausgewählte Zeilen behaupten keinen Lauf.
Ein erfolgreiches Zwei-Zellen-Aggregat zertifiziert weder alle Connectoren
noch die gesamte Matrix.

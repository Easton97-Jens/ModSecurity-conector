# Native With-CRS/no-MRTS profile contract

**Language:** English | [Deutsch](with-crs-no-mrts-profile-contract.de.md)

## Scope

The product contains four native C/C++ connectors: Apache, NGINX, HAProxy HTX,
and patched lighttpd. The current With-CRS/no-MRTS CI profile qualifies two
host routes: Apache and patched lighttpd. Its active matrix executes one
selected CRS block case on each of these hosts. A passing result is limited to
that case, the pinned CRS rule and source, and the exact candidate revision.

NGINX and HAProxy HTX remain outside this CRS gate until native host runtime
evidence and a strict profile receipt are qualified. The former HAProxy
SPOA/SPOP agent route is excluded from the native profile. No result from that
route is attributed to HAProxy HTX.

## Identity and evidence

Each qualified cell binds the candidate head, base, Framework and MRTS
revisions, GitHub run and attempt, CRS source commit, and rule digest. The
workflow-owned cell ID has the form
crs-<github_run_id>-<github_run_attempt>-<connector>. The selected test is
crs_sqli_anomaly_block.

Apache uses its selected case summary, JSONL result, serial audit record, and
cleanup receipt. The profile checks the observed HTTP 403 and CRS rule 942270.
Its allow control remains explicitly unobserved by this selected source.
Patched lighttpd uses a generic native runtime observation with allow 200,
block 403 and rule 942270, complete cleanup, and no-MRTS flags.

The producer writes functional-facts.json, profile-cell-receipt.json, and
manifest.json to a new private cell directory. The aggregate accepts exactly
one Apache and one lighttpd package with matching identities and hashes.
It writes aggregate.json, aggregate.md, aggregate.de.md, the matrix-16
JSON/Markdown files, and a manifest.

## Result meaning

The aggregate covers 16 rows: four native connectors times four CRS/MRTS
variants. The current disposition is 2 passed, 4 blocked, and 10 not run.
The two selected Apache/lighttpd cells are the passed rows. NGINX and HAProxy
HTX With-CRS/no-MRTS are blocked pending native qualification; patched
lighttpd With-MRTS rows remain blocked pending an executable MRTS route.
Unselected rows make no claim of execution. A successful two-cell aggregate
does not certify every connector or make the whole matrix complete.

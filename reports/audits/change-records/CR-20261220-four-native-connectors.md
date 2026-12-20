# Four native C/C++ connectors

**Language:** English | [Deutsch](CR-20261220-four-native-connectors.de.md)

The selected product now contains Apache APXS, NGINX HTTP module, HAProxy HTX
compiled into a patched host, and a module for patched lighttpd. Envoy,
Traefik, external HAProxy agent routes, and stock/sidecar lighttpd product
routes and examples were removed. The root build and active CI entrypoints
select the four native hosts.

The Framework update is a separate prerequisite. Its No-CRS inventory covers
the four native hosts. The current With-CRS/no-MRTS gate executes only Apache
and patched lighttpd; NGINX and HAProxy HTX remain blocked until native CRS
runtime receipts are qualified. No old agent result is relabeled as HTX.

Local checks: generated connector configuration and compiler guides, logical
example matrix, active test inventory, Python workflow contract, native
capabilities, No-CRS documentation, CRS matrix semantics, syntax, and
git diff --check. Full host runtime tests were not run in this change record;
they require an explicit on-demand test run.

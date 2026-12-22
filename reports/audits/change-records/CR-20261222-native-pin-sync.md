# Native Framework pin synchronization

**Language:** English | [Deutsch](CR-20261222-native-pin-sync.de.md)

When Framework source data no longer declares Envoy, the Parent synchronizer must still accept the four native connector inputs. The finite source registry and candidate/handoff allowlists now omit the retired Envoy slot and projection. Absent Envoy, Traefik and obsolete open-connector workflow projections are removed. Existing atomic replacement, rollback, path ownership, candidate parsing and immutable caller checks remain enforced.

This independent prerequisite accepts both the current Framework common data at 412e200b6950bdaa5b79e75a641415056f138f17 and the native cleanup candidate. It changes no Framework gitlink or version pins. Framework retirement and the dependent Parent cleanup are delivered separately.

Validation: 102 focused synchronizer, candidate verifier and reviewed-handoff tests passed using the reviewed native Framework test fixtures. CLI validation against inert copies of current and candidate common data passed without changes. This does not claim that the cleanup candidate is already the Parent's selected Framework revision. Current-head CI and Quality Gate results remain required before integration.

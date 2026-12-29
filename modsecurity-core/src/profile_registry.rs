// SPDX-License-Identifier: Apache-2.0
//! Canonical adapter setup routes from connectors/profile_registry.c/h.
//! Route selection is an operator/adapter decision, never an HTTP-header lookup.

use crate::transaction_contract::{
    Profile, PHASE_MASK_ALL, PHASE_MASK_P1, PHASE_MASK_P2, PHASE_MASK_P3, PHASE_MASK_P4,
};

/// Stable C profile identifiers. This enum adds no inferred/fallback route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ProfileId {
    /// No configured profile.
    Unknown = 0,
    /// Native Apache module.
    Apache = 1,
    /// Native NGINX module.
    Nginx = 2,
    /// HAProxy HTX filter.
    HaproxyHtx = 3,
    // Value 4 is reserved for the retired transport.
    /// Envoy ext_authz.
    EnvoyExtAuthz = 5,
    /// Envoy ext_proc.
    EnvoyExtProc = 6,
    /// Traefik forwardAuth service.
    TraefikForwardauth = 7,
    /// Traefik native middleware/UDS.
    TraefikNativeUds = 8,
    /// Stock lighttpd integration.
    LighttpdStock = 9,
    /// Patched native lighttpd module.
    LighttpdPatched = 10,
}

const REQUEST: u32 = PHASE_MASK_P1 | PHASE_MASK_P2;
const RESPONSE: u32 = PHASE_MASK_P3 | PHASE_MASK_P4;
const fn profile(
    id: ProfileId,
    name: &'static str,
    connector: &'static str,
    adapter: &'static str,
    phases: (u32, u32),
    strict: i32,
) -> Profile<'static> {
    Profile {
        profile_id: id as u32,
        profile_name: Some(name),
        connector_id: Some(connector),
        host_adapter_id: Some(adapter),
        direct_phase_mask: phases.0,
        companion_phase_mask: phases.1,
        strict_post_commit_action: strict,
        private_default_binding: 1,
    }
}
const PROFILES: &[Profile<'static>] = &[
    profile(
        ProfileId::Apache,
        "apache",
        "apache",
        "native-httpd-module",
        (PHASE_MASK_ALL, 0),
        0,
    ),
    profile(
        ProfileId::Nginx,
        "nginx",
        "nginx",
        "native-nginx-http-module",
        (PHASE_MASK_ALL, 0),
        0,
    ),
    profile(
        ProfileId::HaproxyHtx,
        "haproxy-htx",
        "haproxy",
        "htx-filter",
        (PHASE_MASK_ALL, 0),
        0,
    ),
    profile(
        ProfileId::EnvoyExtAuthz,
        "envoy-ext-authz",
        "envoy",
        "ext_authz",
        (REQUEST, RESPONSE),
        1,
    ),
    profile(
        ProfileId::EnvoyExtProc,
        "envoy-ext-proc",
        "envoy",
        "ext_proc",
        (PHASE_MASK_ALL, 0),
        1,
    ),
    profile(
        ProfileId::TraefikForwardauth,
        "traefik-forwardauth",
        "traefik",
        "forwardAuth",
        (REQUEST, RESPONSE),
        1,
    ),
    profile(
        ProfileId::TraefikNativeUds,
        "traefik-native-uds",
        "traefik",
        "native-traefik-middleware",
        (PHASE_MASK_ALL, 0),
        1,
    ),
    profile(
        ProfileId::LighttpdStock,
        "lighttpd-stock",
        "lighttpd",
        "stock-lighttpd-sidecar",
        (PHASE_MASK_ALL, 0),
        1,
    ),
    profile(
        ProfileId::LighttpdPatched,
        "lighttpd-patched",
        "lighttpd",
        "patched-native-lighttpd",
        (PHASE_MASK_ALL, 0),
        1,
    ),
];
const STOCK_TRANSLATION: Profile<'static> = profile(
    ProfileId::LighttpdStock,
    "lighttpd-stock-native-translation",
    "lighttpd",
    "stock-lighttpd",
    (PHASE_MASK_P1 | PHASE_MASK_P3, 0),
    0,
);

/// All nine canonical profiles in their retained registry order. Capability
/// declarations describe the route contract, not current host acceptance.
#[must_use]
pub const fn all() -> &'static [Profile<'static>] {
    PROFILES
}

/// Resolve one exact canonical profile name. Empty/unknown names return None;
/// the route-only stock translation is not a canonical profile-name alias.
#[must_use]
pub fn find(name: &str) -> Option<&'static Profile<'static>> {
    PROFILES
        .iter()
        .find(|profile| profile.profile_name == Some(name))
}

/// Resolve the exact connector/adapter pair, including the stock lighttpd
/// native-translation route. Missing/unknown/mixed pairs never fall back.
#[must_use]
pub fn find_route(connector: &str, adapter: &str) -> Option<&'static Profile<'static>> {
    PROFILES
        .iter()
        .chain(std::iter::once(&STOCK_TRANSLATION))
        .find(|profile| {
            profile.connector_id == Some(connector) && profile.host_adapter_id == Some(adapter)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_routes_are_unique_and_cover_disjoint_request_response_phases() {
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        let mut routes = std::collections::BTreeSet::new();
        assert_eq!(all().len(), 9);
        assert_eq!(
            all()
                .iter()
                .map(|profile| profile.profile_id)
                .collect::<Vec<_>>(),
            [1, 2, 3, 5, 6, 7, 8, 9, 10]
        );
        for profile in all() {
            assert_ne!(profile.profile_id, ProfileId::Unknown as u32);
            assert!(ids.insert(profile.profile_id));
            assert!(names.insert(profile.profile_name.unwrap()));
            assert!(routes.insert((
                profile.connector_id.unwrap(),
                profile.host_adapter_id.unwrap()
            )));
            assert_eq!(profile.direct_phase_mask & profile.companion_phase_mask, 0);
            assert_eq!(
                profile.direct_phase_mask | profile.companion_phase_mask,
                PHASE_MASK_ALL
            );
            assert!(std::ptr::eq(
                find(profile.profile_name.unwrap()).unwrap(),
                profile
            ));
            assert!(std::ptr::eq(
                find_route(
                    profile.connector_id.unwrap(),
                    profile.host_adapter_id.unwrap()
                )
                .unwrap(),
                profile
            ));
        }
    }
    #[test]
    fn unknown_or_mixed_routes_have_no_fallback_and_translation_stays_distinct() {
        for name in [
            "",
            "TRAEFIK-FORWARDAUTH",
            "traefik",
            "haproxy-spoe-spop",
            "lighttpd-stock-native-translation",
        ] {
            assert!(find(name).is_none());
        }
        for (connector, adapter) in [
            ("", "forwardAuth"),
            ("traefik", ""),
            ("traefik", "ext_proc"),
            ("envoy", "forwardAuth"),
            ("haproxy", "spoe-spop-agent"),
            ("Traefik", "forwardAuth"),
        ] {
            assert!(find_route(connector, adapter).is_none());
        }
        let canonical = find("lighttpd-stock").unwrap();
        let translation = find_route("lighttpd", "stock-lighttpd").unwrap();
        assert_eq!(canonical.profile_id, translation.profile_id);
        assert_ne!(canonical.profile_name, translation.profile_name);
        assert_eq!(canonical.direct_phase_mask, PHASE_MASK_ALL);
        assert_eq!(translation.direct_phase_mask, PHASE_MASK_P1 | PHASE_MASK_P3);
        assert_eq!(translation.strict_post_commit_action, 0);
    }
}

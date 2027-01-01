// SPDX-License-Identifier: Apache-2.0
//! Native NGINX HTTP module. The official ngx/nginx-sys bindings generate the
//! descriptor for the selected NGINX build. Request-pool cleanup owns each
//! transaction; worker-local Rc owners keep the engine on its event-loop thread.
//! libModSecurity is external and reached exclusively through modsecurity-rs.

mod buffered;
mod config;
// Host callbacks resolve against NGINX, not a standalone libtest executable.
// Normal builds/Clippy compile them; native host tests execute them.
#[cfg(not(test))]
mod ctx;
#[cfg(not(test))]
mod ffi;
#[cfg(not(test))]
mod headers;
mod mapping;
mod response_output;

#[cfg(not(test))]
pub use config::NgxMainConf;
pub use config::{NgxLocConf, RuleSource};
#[cfg(not(test))]
pub use ctx::NgxRequestCtx;
pub use mapping::{map_request_head, map_response_head};

pub const INTEGRATION_MODE: &str = "native-nginx-http-module";
pub const CONTRACT_PROFILES: &[&str] = &["nginx"];

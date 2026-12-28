// SPDX-License-Identifier: Apache-2.0
fn main() {
    #[cfg(target_arch = "wasm32")]
    modsecurity_traefik_wasm_mse1::initialize();
}

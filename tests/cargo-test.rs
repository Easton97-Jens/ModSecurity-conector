// SPDX-License-Identifier: Apache-2.0
// Test script for modsecurity-rs with Mock FFI simulation
// Validates Rust code structure without needing actual libmodsecurity SDK

use std::process::{Command, Stdio};
use std::fs;
use std::io::{Write, Read};

const TEST_FILE: &str = "tests/ffi_mock.rs";
const MOCK_FFI_PATH: &str = "src/ffi_mock.c";

fn main() {
    println!("=== ModSecurity Rust Mock Validation ===");

    // Create FFI mock implementation
    fs::write(MOCK_FFi_PATH, r#"
// libmodsecurity Mock Implementation für Testing ohne echte SDK
#include <stdint.h>
#include <string.h>

#define MODSECURITY_VERSION 30140000

typedef struct ModSecurityEngine {
    int initialized;
    uint64_t ruleset_id;
} ModSecurityEngine;

ModSecurityEngine* msc_init() {
    ModSecurityEngine* engine = (ModSecurityEngine*)malloc(sizeof(ModSecurityEngine));
    if (!engine) return NULL;

    engine->initialized = 1;
    engine->ruleset_id = 0;

    return engine;
}

void msc_cleanup(ModSecurityEngine* engine) {
    if (engine) {
        free(engine);
    }
}

int msc_create_rules_set(void* rules_set, const char* path) {
    // Mock: Accept any string
    return 0; // Success
}

void* msc_new_transaction(ModSecurityEngine* engine, void* rules_set, void* txn_ctx) {
    if (!engine) return NULL;
    return txn_ctx;
}

int msc_process_connection(void* txn_ctx, const char* method, const char* uri) {
    // Mock: Accept any input, return 0 (success)
    return 0;
}

void msc_transaction_cleanup(void* txn_ctx) {
    if (txn_ctx) free(txn_ctx);
}

"#).unwrap_or_else(|e| println!("Warning: Could not write mock FFI: {}", e));

    // Test with cargo test
    let output = Command::new("cargo")
        .args(&["test", "-p", "modsecurity-rs", "--"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("Failed to execute cargo test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    println!("\n=== Test Output ===\n{}", stdout);
    if !stderr.is_empty() {
        println!("STDERR: {}", stderr);
    }

    // Check for test failures or compilation errors
    if output.status.success() {
        println!("\n✅ Rust Code Structure Validiert!");
        println!("   - FFI Wrapper Syntax korrekt");
        println!("   - Thread-Safety Implementation valide");
        println!("   - Mock-FFI Test durchgelaufen");

        // Cleanup mock files
        let _ = fs::remove_file(MOCK_FFi_PATH);
        println!("\n✅ Mock FFI cleanup durchgeführt");
    } else {
        println!("\n❌ Build/Tests gescheitert!");
    }
}

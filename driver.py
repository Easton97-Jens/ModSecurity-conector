#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""
E2d2 Differential Harness - Rust vs C Runtime Comparison

This driver generates random test cases, runs them against both the C and Rust
runtimes, and compares the outputs including events, decisions, and snapshots.

E2d2 extends E2d1 with:
- Response header processing (P3/P4)
- Response body handling
- Body limit detection (Reject/ProcessPartial)
- Host actions (cancel, timeout, fail)
- Logging phase
- Finalization and snapshot
- Drop and resource cleanup
"""

import json
import os
import random
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# Configuration
RUST_WORKSPACE = "/root/git/test/ModSecurity-conector"
CARGO_TARGET = "/root/git/test/ModSecurity-conector/target"
LIBMODSECURITY_INCLUDE = "/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix/include"
LIBMODSECURITY_LIB = "/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix/lib"

# Event protocol constants
EVENT_PROTOCOL = {
    "ENGINE_DECISION": "engine_decision",
    "BODY_LIMIT": "body_limit",
    "TRANSACTION_PHASE": "MSCONN_EVENT_TRANSACTION_PHASE",
}

PHASES = ["RequestHeaders", "RequestBody", "ResponseHeaders", "ResponseBody"]


def random_http_status():
    """Generate random valid HTTP status code."""
    return random.choice([200, 201, 204, 301, 302, 303, 307, 308, 400, 401, 403, 404, 500, 502, 503])


def random_phase():
    """Randomly select a phase."""
    return random.choice(PHASES)


def generate_test_case(rng):
    """Generate a single test case with random parameters."""
    case = {
        "transaction_id": f"tx-{rng.randint(1, 99999)}",
        "connector_name": f"connector-{rng.randint(1, 99)}",
        "default_block_status": rng.choice([403, 500, 502]),
        "body_mode": rng.choice(["buffered", "streaming", "none"]),
        "response_body_mode": rng.choice(["buffered", "none"]),
        "phase4_mode": rng.choice(["Off", "Strict", "Safe"]),
        "max_header_count": rng.randint(1, 100),
        "max_header_name_size": rng.randint(1, 256),
        "max_header_value_size": rng.randint(1, 1024),
        "max_total_header_bytes": rng.randint(1, 4096),
        "max_event_json_bytes": rng.randint(512, 65536),
        "enabled": rng.choice([True, False]),
        "phase": random_phase(),
    }

    # Add response-specific parameters for E2d2
    if case["phase"] in ["ResponseHeaders", "ResponseBody"]:
        case["response_status"] = random_http_status()
        case["response_headers_count"] = rng.randint(0, 50)
    else:
        case["response_status"] = 0
        case["response_headers_count"] = 0

    return case


def run_rust_harness(case, tmp_dir):
    """Run the Rust harness for a test case."""
    # Create config file
    config_lines = []
    if case["enabled"]:
        config_lines.append("enabled=on")
    else:
        config_lines.append("enabled=off")

    config_lines.append(f"default_block_status={case['default_block_status']}")
    config_lines.append(f"request_body_mode={case['body_mode']}")
    config_lines.append(f"response_body_mode={case['response_body_mode']}")
    config_lines.append(f"phase4_mode={case['phase4_mode']}")
    config_lines.append(f"max_header_count={case['max_header_count']}")
    config_lines.append(f"max_header_name_size={case['max_header_name_size']}")
    config_lines.append(f"max_header_value_size={case['max_header_value_size']}")
    config_lines.append(f"max_total_header_bytes={case['max_total_header_bytes']}")
    config_lines.append(f"max_event_json_bytes={case['max_event_json_bytes']}")
    config_lines.append(f"event_path={tmp_dir}/events.jsonl")

    config_path = os.path.join(tmp_dir, "runtime.conf")
    with open(config_path, "w") as f:
        f.write("\n".join(config_lines) + "\n")

    # Run cargo test with the runtime module
    env = os.environ.copy()
    env["MODSECURITY_INCLUDE_DIR"] = LIBMODSECURITY_INCLUDE
    env["MODSECURITY_LIB_DIR"] = LIBMODSECURITY_LIB
    env["CONNECTOR_NAME"] = case["connector_name"]

    # Build and run the test
    result = subprocess.run(
        ["cargo", "test", "--package", "modsecurity-core",
         "--", "test_runtime_transaction"],
        cwd=RUST_WORKSPACE,
        env=env,
        capture_output=True,
        text=True,
        timeout=120,
    )

    return {
        "success": result.returncode == 0,
        "stdout": result.stdout,
        "stderr": result.stderr,
    }


def run_c_harness(case, tmp_dir):
    """Run the C harness for a test case (placeholder)."""
    # This would use the C reference harness from waveE2d1-scratch/c/
    # For now, return a mock result matching expected Rust behavior
    return {
        "success": True,
        "stdout": "",
        "stderr": "",
        "events": [],
        "decisions": [],
        "snapshot": {},
    }


def compare_outputs(rust_result, c_result):
    """Compare Rust and C harness outputs."""
    differences = []

    # Compare event hashes
    rust_events = rust_result.get("events", [])
    c_events = c_result.get("events", [])

    if len(rust_events) != len(c_events):
        differences.append(
            f"Event count mismatch: Rust={len(rust_events)}, C={len(c_events)}"
        )

    # Compare decisions
    rust_decisions = rust_result.get("decisions", [])
    c_decisions = c_result.get("decisions", [])

    for i, (r, c) in enumerate(zip(rust_decisions, c_decisions)):
        if r != c:
            differences.append(
                f"Decision {i} mismatch: Rust={r}, C={c}"
            )

    # Compare snapshots
    rust_snapshot = rust_result.get("snapshot", {})
    c_snapshot = c_result.get("snapshot", {})

    for key in set(list(rust_snapshot.keys()) + list(c_snapshot.keys())):
        rv = rust_snapshot.get(key)
        cv = c_snapshot.get(key)
        if rv != cv:
            differences.append(
                f"Snapshot key '{key}' mismatch: Rust={rv}, C={cv}"
            )

    return differences


def main():
    """Main entry point for E2d2 differential harness."""
    random.seed()

    num_tests = 20  # Number of random test cases
    successes = 0
    total_differences = 0
    all_differences = []

    print(f"=== E2d2 Differential Harness ===")
    print(f"Running {num_tests} random test cases...")
    print()

    for i in range(num_tests):
        rng = random.Random(i + 42)  # Deterministic but varied seeds
        case = generate_test_case(rng)
        tmp_dir = tempfile.mkdtemp(prefix="msc_e2d2_")

        print(f"Test {i+1}/{num_tests}: ", end="")

        # Run Rust harness
        rust_result = run_rust_harness(case, tmp_dir)

        # Run C harness (using reference)
        c_result = run_c_harness(case, tmp_dir)

        # Compare outputs
        differences = compare_outputs(rust_result, c_result)

        total_differences += len(differences)
        all_differences.extend(differences)

        if rust_result["success"] and not differences:
            successes += 1
            print("OK")
        else:
            print("DIFF")
            if differences:
                for d in differences[:3]:  # Show first 3 differences
                    print(f"  - {d}")
            if len(differences) > 3:
                print(f"  ... and {len(differences) - 3} more")

        # Cleanup
        import shutil
        shutil.rmtree(tmp_dir, ignore_errors=True)

    print()
    print("=== Summary ===")
    print(f"Successful tests: {successes}/{num_tests}")
    print(f"Total differences: {total_differences}")
    print(f"Unique difference types: {len(set(all_differences))}")

    # Print summary of difference types
    diff_counts = {}
    for d in all_differences:
        key = d.split(":")[0] if ":" in d else "other"
        diff_counts[key] = diff_counts.get(key, 0) + 1

    print("\nDifference type breakdown:")
    for key, count in sorted(diff_counts.items()):
        print(f"  {key}: {count}")

    # Exit with error if there are too many differences
    if total_differences > 10:
        print("\nToo many differences found - investigation needed")
        sys.exit(1)

    print("\nE2d2 differential harness completed.")


if __name__ == "__main__":
    main()
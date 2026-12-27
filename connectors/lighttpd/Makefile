REPO_ROOT ?= ../..
FRAMEWORK_ROOT ?= $(REPO_ROOT)/modules/ModSecurity-test-Framework

# Explicit environment for pinned Framework test entrypoints.
PYTHON ?= python3
CONNECTOR_ROOT := $(abspath $(CURDIR)/../..)
CONNECTOR_REVISION := $(shell git -C "$(CONNECTOR_ROOT)" rev-parse HEAD)
TEST_ROOT := $(FRAMEWORK_ROOT)
CONNECTOR_TEST_PROFILE ?= h1
CONNECTOR_TEST_OUTPUT_ROOT ?= $(if $(RUNNER_TEMP),$(RUNNER_TEMP),$(TMP_ROOT))
export CONNECTOR_ROOT CONNECTOR_REVISION FRAMEWORK_ROOT TEST_ROOT CONNECTOR_TEST_PROFILE CONNECTOR_TEST_OUTPUT_ROOT
export PYTHONPATH := $(TEST_ROOT):$(TEST_ROOT)/connector_suite
export PYTHONSAFEPATH := 1
export PYTHONNOUSERSITE := 1
ACTIVE_TEST_RUNNER = $(PYTHON) -P -m modsecurity_test_framework.connector
BUILD_ROOT ?= $(if $(XDG_STATE_HOME),$(XDG_STATE_HOME),$(HOME)/.local/state)/ModSecurity-conector-build

.PHONY: self-test build-lighttpd-connector check-lighttpd-core-patch
.PHONY: apply-lighttpd-core-patch build-lighttpd-patched-core
.PHONY: build-lighttpd-patched-host build-lighttpd-patched-connector
.PHONY: check-lighttpd-patched-host runtime-smoke-lighttpd-patched
.PHONY: check-lighttpd-config start-smoke-lighttpd runtime-smoke-lighttpd
.PHONY: no-crs-baseline-lighttpd clean


self-test: check-lighttpd-core-patch

build-lighttpd-connector:
	BUILD_ROOT="$(BUILD_ROOT)" sh build/build_module.sh

check-lighttpd-core-patch:
	BUILD_ROOT="$(BUILD_ROOT)" sh build/apply_core_patch.sh --check

apply-lighttpd-core-patch:
	BUILD_ROOT="$(BUILD_ROOT)" sh build/apply_core_patch.sh --apply

build-lighttpd-patched-core:
	BUILD_ROOT="$(BUILD_ROOT)" sh build/build_patched_core.sh

build-lighttpd-patched-host: build-lighttpd-patched-core
	BUILD_ROOT="$(BUILD_ROOT)" sh build/build_patched_host.sh

build-lighttpd-patched-connector: build-lighttpd-patched-host

check-lighttpd-patched-host: build-lighttpd-patched-host
	BUILD_ROOT="$(BUILD_ROOT)" sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/lighttpd/harness/check_patched_lifecycle_host.sh"

runtime-smoke-lighttpd-patched: build-lighttpd-patched-host
	@if [ "$(ON_DEMAND_TESTS)" != 1 ]; then \
		[ "$${MSCONNECTOR_CRS_RUNTIME:-0}" = 1 ] || { echo "FAIL: specialist native lifecycle requires explicit ON_DEMAND_TESTS=1" >&2; exit 2; }; \
		$(ACTIVE_TEST_RUNNER) --check --execution runtime.crs.lighttpd; \
	fi
	BUILD_ROOT="$(BUILD_ROOT)" sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/lighttpd/harness/run_patched_lifecycle_smoke.sh"

check-lighttpd-config: build-lighttpd-connector
	$(if $(filter 1,$(ON_DEMAND_TESTS)),,$(error standalone lifecycle diagnostic is archived; explicit ON_DEMAND_TESTS=1 is required))
	BUILD_ROOT="$(BUILD_ROOT)" sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/lighttpd/harness/check_lighttpd_config.sh"

start-smoke-lighttpd: build-lighttpd-connector
	$(if $(filter 1,$(ON_DEMAND_TESTS)),,$(error standalone lifecycle diagnostic is archived; explicit ON_DEMAND_TESTS=1 is required))
	BUILD_ROOT="$(BUILD_ROOT)" sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/lighttpd/harness/start_lighttpd_smoke.sh"

runtime-smoke-lighttpd: build-lighttpd-connector
	@if [ "$(ON_DEMAND_TESTS)" != 1 ]; then $(ACTIVE_TEST_RUNNER) --check --execution runtime.no-crs.lighttpd; fi
	BUILD_ROOT="$(BUILD_ROOT)" sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/lighttpd/harness/runtime_lighttpd_smoke.sh"

no-crs-baseline-lighttpd: export MSCONNECTOR_NO_CRS_BASELINE := 1
no-crs-baseline-lighttpd: runtime-smoke-lighttpd

clean:
	rm -rf "$(BUILD_ROOT)/lighttpd-connector" \
		"$(BUILD_ROOT)/lighttpd-core-patched"

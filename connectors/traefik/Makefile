PYTHON ?= python3

# Freeze command-line values before the first $(shell) call constructs its
# environment; otherwise their recursive Make syntax can execute during parse.
override TRAEFIK_BIN := $(value TRAEFIK_BIN)
override TRAEFIK_ENGINE_SOCKET_PARENT := $(value TRAEFIK_ENGINE_SOCKET_PARENT)
override TRAEFIK_ENGINE_SOCKET_TEST_PARENT := $(value TRAEFIK_ENGINE_SOCKET_TEST_PARENT)
override PYTHON := $(value PYTHON)

# BUILD_ROOT is supplied by direct callers and the lifecycle runner. Freeze it
# before export so a command-line value cannot retain active Make syntax.
override BUILD_ROOT := $(value BUILD_ROOT)
override MODSECURITY_INCLUDE_DIR := $(value MODSECURITY_INCLUDE_DIR)
override MODSECURITY_LIB_DIR := $(value MODSECURITY_LIB_DIR)
override MODSECURITY_PREFIX := $(value MODSECURITY_PREFIX)

# Build the repository-owned default from the frozen raw BUILD_ROOT, but
# preserve a caller-provided root literally below. External text must never
# become active Make syntax.
ifeq ($(origin TRAEFIK_NATIVE_RUNTIME_ROOT), undefined)
TRAEFIK_NATIVE_RUNTIME_ROOT := $(value BUILD_ROOT)/traefik-native-middleware/runtime-smoke
else
override TRAEFIK_NATIVE_RUNTIME_ROOT := $(value TRAEFIK_NATIVE_RUNTIME_ROOT)
endif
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
# Keep the public Framework runner signature while transporting the actual
# interpreter through its literal exported value. Scope the safe recipe form
# to every caller and keep it out of prerequisites and recursive Make inputs.
check-config runtime-smoke runtime-smoke-traefik-native test-engine-service: private override ACTIVE_TEST_RUNNER = "$${PYTHON}" -P -m modsecurity_test_framework.connector

# Shared read-only host-runtime gate. These snapshots are exported to the
# recursive root make; the recipe itself contains no caller-controlled shell
# interpolation.
ifeq ($(origin TRAEFIK_HOSTRUNTIME_PROFILE), undefined)
TRAEFIK_HOSTRUNTIME_PROFILE := traefik-forwardauth
endif
# Do not inspect the caller-provided profile in Make conditionals. The root
# checker validates the raw profile after safe argument transport; callers may
# select narrower runtime and binary roots explicitly when needed.
override TRAEFIK_HOSTRUNTIME_DEFAULT_ROOT := $(abspath $(BUILD_ROOT)/hostruntime/traefik)
override TRAEFIK_HOSTRUNTIME_DEFAULT_BINARY_ROOT := $(abspath $(BUILD_ROOT)/hostruntime/traefik)
ifeq ($(origin TRAEFIK_HOSTRUNTIME_LOCK), undefined)
TRAEFIK_HOSTRUNTIME_LOCK := $(abspath $(FRAMEWORK_ROOT)/ci/provisioning/runtime-component-lock.json)
endif
ifeq ($(origin TRAEFIK_HOSTRUNTIME_RUNTIME_ROOT), undefined)
TRAEFIK_HOSTRUNTIME_RUNTIME_ROOT := $(abspath $(TRAEFIK_HOSTRUNTIME_DEFAULT_ROOT))
endif
ifeq ($(origin TRAEFIK_HOSTRUNTIME_BINARY_ROOT), undefined)
TRAEFIK_HOSTRUNTIME_BINARY_ROOT := $(abspath $(TRAEFIK_HOSTRUNTIME_DEFAULT_BINARY_ROOT))
endif
ifeq ($(origin TRAEFIK_HOSTRUNTIME_EXPECTED_VERSION), undefined)
TRAEFIK_HOSTRUNTIME_EXPECTED_VERSION :=
endif
ifeq ($(origin TRAEFIK_HOSTRUNTIME_BINARY), undefined)
TRAEFIK_HOSTRUNTIME_BINARY :=
endif
ifeq ($(origin TRAEFIK_HOSTRUNTIME_PREFLIGHT_OUTPUT_DIR), undefined)
TRAEFIK_HOSTRUNTIME_PREFLIGHT_OUTPUT_DIR := $(abspath $(TRAEFIK_HOSTRUNTIME_DEFAULT_ROOT)/preflight)
endif
# Command-line hostruntime values are transported explicitly by the wrapper.
# Prevent GNU Make from expanding and auto-exporting their raw text first.
unexport TRAEFIK_HOSTRUNTIME_PROFILE TRAEFIK_HOSTRUNTIME_LOCK \
	TRAEFIK_HOSTRUNTIME_EXPECTED_VERSION TRAEFIK_HOSTRUNTIME_BINARY \
	TRAEFIK_HOSTRUNTIME_LOCK_ROOT TRAEFIK_HOSTRUNTIME_RUNTIME_ROOT \
	TRAEFIK_HOSTRUNTIME_BINARY_ROOT TRAEFIK_HOSTRUNTIME_PREFLIGHT_OUTPUT_DIR

.PHONY: build-connector build-traefik-connector build-forwardauth-service check-config check-traefik-config start-smoke start-smoke-traefik runtime-smoke runtime-smoke-traefik runtime-smoke-traefik-native hostruntime-preflight-traefik hostruntime-preflight-traefik-forwardauth hostruntime-preflight-traefik-native no-crs-baseline-traefik build-starter build-decision-service build-forwardauth-starter self-test self-test-decision-service self-test-forwardauth build-native-middleware build-traefik-native-middleware test-native-middleware test-traefik-native-middleware check-native-middleware build-engine-service test-engine-service clean

# Take variable names, not their values: this preserves caller text as data,
# doubles Make metacharacters for the child Make process, and shell-quotes the
# resulting environment assignments as one argument each.
hostruntime_wrapper_escape_dollars = $(subst $$,$$$$,$(value $(1)))
hostruntime_wrapper_safe_quote = '$(subst ','"'"',$(call hostruntime_wrapper_escape_dollars,$(1)))'
hostruntime-preflight-traefik:
	env \
		MAKEFLAGS=$(call hostruntime_wrapper_safe_quote,MFLAGS) \
		MAKEOVERRIDES='' \
		HOSTRUNTIME_CONNECTOR='traefik' \
		HOSTRUNTIME_PROFILE=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_PROFILE) \
		HOSTRUNTIME_EXPECTED_VERSION=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_EXPECTED_VERSION) \
		HOSTRUNTIME_BINARY=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_BINARY) \
		HOSTRUNTIME_BINARY_ROOT=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_BINARY_ROOT) \
		HOSTRUNTIME_LOCK=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_LOCK) \
		HOSTRUNTIME_LOCK_PROFILE=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_PROFILE) \
		HOSTRUNTIME_RUNTIME_ROOT=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_RUNTIME_ROOT) \
		HOSTRUNTIME_PREFLIGHT_OUTPUT_DIR=$(call hostruntime_wrapper_safe_quote,TRAEFIK_HOSTRUNTIME_PREFLIGHT_OUTPUT_DIR) \
		$(MAKE) -C ../.. hostruntime-preflight

hostruntime-preflight-traefik-forwardauth:
	$(MAKE) TRAEFIK_HOSTRUNTIME_PROFILE=traefik-forwardauth hostruntime-preflight-traefik

hostruntime-preflight-traefik-native:
	$(MAKE) TRAEFIK_HOSTRUNTIME_PROFILE=traefik-native hostruntime-preflight-traefik

build-connector:
	build/build-connector.sh

build-traefik-connector: build-connector build-native-middleware

build-forwardauth-service: build-connector

check-config: build-connector
	@if [ "$(ON_DEMAND_TESTS)" != 1 ]; then $(ACTIVE_TEST_RUNNER) --check --execution runtime.config.traefik; fi
	scripts/check-config.sh

check-traefik-config: check-config

start-smoke: build-connector
	$(if $(filter 1,$(ON_DEMAND_TESTS)),,$(error standalone lifecycle diagnostic is archived; explicit ON_DEMAND_TESTS=1 is required))
	"$(FRAMEWORK_ROOT)/connector_suite/adapters/traefik/scripts/start-smoke.sh"

start-smoke-traefik: start-smoke

runtime-smoke: build-connector
	@if [ "$(ON_DEMAND_TESTS)" != 1 ]; then $(ACTIVE_TEST_RUNNER) --check --execution runtime.no-crs.traefik; fi
	"$(FRAMEWORK_ROOT)/connector_suite/adapters/traefik/scripts/runtime-smoke.sh"

runtime-smoke-traefik: runtime-smoke

# This route is intentionally separate from forwardAuth compatibility smoke.
# It proves the pinned Traefik host selects the local plugin and its private
# persistent UDS Common/libmodsecurity engine. It remains non-promoted targeted
# evidence rather than a capability declaration.
export BUILD_ROOT MODSECURITY_INCLUDE_DIR MODSECURITY_LIB_DIR MODSECURITY_PREFIX
export TRAEFIK_BIN TRAEFIK_NATIVE_RUNTIME_ROOT TRAEFIK_ENGINE_SOCKET_PARENT TRAEFIK_ENGINE_SOCKET_TEST_PARENT PYTHON
runtime-smoke-traefik-native:
	@if [ "$(ON_DEMAND_TESTS)" != 1 ]; then \
		[ "$${MSCONNECTOR_CRS_RUNTIME:-0}" = 1 ] || { echo "FAIL: specialist native lifecycle requires explicit ON_DEMAND_TESTS=1" >&2; exit 2; }; \
		$(ACTIVE_TEST_RUNNER) --check --execution runtime.crs.traefik; \
	fi
	sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/traefik/scripts/runtime-native-middleware.sh"

no-crs-baseline-traefik: export MSCONNECTOR_NO_CRS_BASELINE := 1
no-crs-baseline-traefik: runtime-smoke-traefik

build-starter:
	build/build-starter.sh build-starter

build-decision-service:
	build/build-starter.sh build-decision-service

build-forwardauth-starter: build-connector

self-test: self-test-decision-service

self-test-decision-service:
	$(MAKE) -C ../.. framework-native-selftest NATIVE_TEST_TARGET=traefik-decision-service

self-test-forwardauth: self-test-decision-service

# The native Go middleware is selected only by the separate non-promoted
# full-lifecycle host probe. These source-build targets never start its engine
# or replace/invoke the C forwardAuth compatibility service targets above.
build-native-middleware:
	build/build-native-middleware.sh build

build-traefik-native-middleware: build-native-middleware

test-native-middleware:
	$(MAKE) -C ../.. framework-go-test GO_TEST_MODULE=connectors/traefik/native_middleware

test-traefik-native-middleware: test-native-middleware

check-native-middleware: test-native-middleware

build-engine-service:
	build/build-engine-service.sh build

test-engine-service: build-engine-service
ifeq ($(ON_DEMAND_TESTS),1)
	$(MAKE) -C ../.. framework-native-selftest NATIVE_TEST_TARGET=traefik-engine
	sh "$(FRAMEWORK_ROOT)/connector_suite/adapters/traefik/build/test-engine-service-runtime.sh"
else
	$(ACTIVE_TEST_RUNNER) --group traefik-python
endif

clean:
	build/build-starter.sh clean
	build/build-connector.sh clean
	build/build-native-middleware.sh clean
	build/build-engine-service.sh clean

/* SPDX-License-Identifier: Apache-2.0 */
#define _POSIX_C_SOURCE 200809L

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <pthread.h>

#include "haproxy_modsecurity_binding.h"
#include "haproxy_spop_response_companion_backend.h"
#include "msconnector/event.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/memory.h"
#include "msconnector/transaction_contract.h"

/*
 * The SPOP agent is one translation unit split into private parts by
 * responsibility. Each part may use the definitions of the parts before
 * it, so keep this order.
 */
#include "haproxy_spop_runtime_types.h"
#include "haproxy_spop_runtime_support.h"
#include "haproxy_spop_runtime_wire.h"
#include "haproxy_spop_runtime_notify.h"
#include "haproxy_spop_runtime_frames.h"
#include "haproxy_spop_runtime_config.h"
#include "haproxy_spop_runtime_decision_log.h"
#include "haproxy_spop_runtime_transactions.h"
#include "haproxy_spop_runtime_production.h"
#include "haproxy_spop_runtime_owner_queue.h"
#include "haproxy_spop_runtime_native_bridge.h"
#include "haproxy_spop_runtime_connections.h"
#include "haproxy_spop_runtime_agent.h"

static void print_usage(const char *program) {
    fprintf(stderr, "usage: %s --describe|--serve --host 127.0.0.1 --port PORT --ready-file PATH --pid-file PATH --port-file PATH --log-file PATH [--rules-file PATH] [--crs-preamble-file PATH]|--listen HOST:PORT [--config PATH] [--rules-file PATH] [--rules-dir PATH] [--modsecurity-conf PATH] [--crs-root PATH] [--decision-log PATH] [--log-file -|PATH] [--mode block|detect-only] [--fail-mode open|closed]\n", program);
}

static int next_command_value(
        int argc,
        char **argv,
        int *index,
        const char **value) {
    if (*index >= argc) {
        return -1;
    }
    *value = argv[*index];
    ++*index;
    return 0;
}

static int load_production_config_files(
        agent_config *config,
        int argc,
        char **argv) {
    int index = 1;

    while (index < argc) {
        const char *option = argv[index++];
        const char *value = 0;

        if (strcmp(option, "--config") != 0) {
            continue;
        }
        if (next_command_value(argc, argv, &index, &value) != 0 ||
                load_config_file(config, value) != 0) {
            fprintf(stderr, "failed to load config file: %s\n",
                value != 0 ? value : "");
            return -1;
        }
    }
    return 0;
}

static int parse_production_options(agent_config *config, int argc, char **argv) {
    int index = 1;

    while (index < argc) {
        const char *option = argv[index++];
        const char *value;

        if (strcmp(option, "--config") == 0) {
            if (next_command_value(argc, argv, &index, &value) != 0) {
                return -1;
            }
            continue;
        }
        if (strcmp(option, "--debug") == 0) {
            config->debug = 1;
            continue;
        }
        if (strcmp(option, "--enable-response-headers") == 0) {
            config->response_phases_enabled = 1;
            continue;
        }
        if (strncmp(option, "--", 2) != 0 ||
                next_command_value(argc, argv, &index, &value) != 0 ||
                config_set(config, option + 2, value) != 0) {
            return -1;
        }
    }
    return 0;
}

static int has_production_rules(const agent_config *config) {
    return config->rules_file[0] != '\0' || config->rules_dir[0] != '\0' ||
        config->modsecurity_conf[0] != '\0' || config->crs_root[0] != '\0';
}

static int validate_production_config(const agent_config *config) {
    if (config == 0) {
        return -1;
    }
    if (!valid_loopback_host(config->host)) {
        fprintf(stderr,
            "SPOP listener must use 127.0.0.1 because the transport is unauthenticated\n");
        return -1;
    }
    if (!production_config_has_safe_peer_limits(config)) {
        fprintf(stderr,
            "worker-count/max-transactions must stay within the bounded peer-cache limits\n");
    }
    if (!valid_fail_mode(config->fail_mode)) {
        fprintf(stderr, "fail-mode must be exactly open or closed; invalid value rejected\n");
        return -1;
    }
    if (strcmp(config->response_companion, "none") != 0 &&
            strcmp(config->response_companion, "native-htx") != 0) {
        fprintf(stderr,
            "response-companion must be none or native-htx; unknown companion rejected\n");
        return -1;
    }
    /* Raw SPOE/SPOP has no HTTP response-EOS transport.  native-htx is the
     * explicit owner-preserving deployment: SPOP publishes one bounded opaque
     * handle, while the HTX filter claims it for P3/P4.  Bind its private UDS
     * endpoint and peer identity before the agent can
     * start; the SPOP process must never fabricate an HTX callback or expose
     * a native transaction pointer. */
    if (strcmp(config->response_companion, "native-htx") == 0 &&
            (config->response_companion_socket[0] == '\0' ||
             config->response_companion_uid == UINT_MAX ||
             config->response_companion_gid == UINT_MAX)) {
        fprintf(stderr,
            "native-htx requires response-companion-socket, response-companion-uid/gid\n");
        return -1;
    }
    /* native-htx is a complete response companion: the SPOP owner publishes
     * one bounded handle and the native HTX filter claims it before P3, sends
     * borrowed P4 chunks, and closes at exactly one response EOS.  The
     * deployment-specific private socket/UID/GID checks above are
     * mandatory; the combined host lifecycle is covered by the connector
     * harness and component tests. */
    if (strcmp(config->response_companion, "none") == 0 &&
            config->response_body_timeout_ms > 0U) {
        fprintf(stderr,
            "response-body-timeout must be zero with response-companion=none: selected SPOE/SPOP has no response-body stream\n");
        return -1;
    }
    /* The response-companion=none path has no response EOS.  Reject its P3/P4
     * activation rather than accepting P3 alone and discarding an unfinished
     * P4. native-htx has already satisfied the explicit private-UDS/identity
     * bounds above and transfers only an opaque bounded handle to the HTX
     * filter, never an SPOP-owned native transaction pointer. */
    if (config->response_phases_enabled) {
        if (strcmp(config->response_companion, "none") != 0) {
            return 0;
        }
        fprintf(stderr,
            "response phases require an integrated P3/P4 shared-transaction adapter; response-companion=none has no bridge\n");
        return -1;
    }
    return 0;
}

static int run_production_agent_command(int argc, char **argv) {
    agent_config config;

    config_init(&config);
    if (load_production_config_files(&config, argc, argv) != 0 ||
            parse_production_options(&config, argc, argv) != 0 ||
            validate_production_config(&config) != 0 ||
            config.port == 0U || !has_production_rules(&config)) {
        print_usage(argv[0]);
        return 2;
    }
    return run_agent_server(&config);
}

static int assign_legacy_option(
        legacy_server_config *config,
        const char *option,
        const char *value) {
    if (strcmp(option, "--host") == 0) {
        config->host = value;
    } else if (strcmp(option, "--port") == 0) {
        unsigned int port;
        if (parse_bounded_uint_range(value, 1UL, 65535UL, &port) != 0) {
            return -1;
        }
        config->port = port;
    } else if (strcmp(option, "--ready-file") == 0) {
        config->ready_file = value;
    } else if (strcmp(option, "--pid-file") == 0) {
        config->pid_file = value;
    } else if (strcmp(option, "--port-file") == 0) {
        config->port_file = value;
    } else if (strcmp(option, "--log-file") == 0) {
        config->log_file = value;
    } else if (strcmp(option, "--rules-file") == 0) {
        config->rules_file = value;
    } else if (strcmp(option, "--crs-preamble-file") == 0) {
        config->crs_preamble_file = value;
    } else {
        return -1;
    }
    return 0;
}

static int run_legacy_server_command(int argc, char **argv) {
    legacy_server_config config;
    int index = 2;

    memset(&config, 0, sizeof(config));
    config.host = "127.0.0.1";
    while (index < argc) {
        const char *option = argv[index++];
        const char *value;

        if (next_command_value(argc, argv, &index, &value) != 0 ||
                assign_legacy_option(&config, option, value) != 0) {
            print_usage(argv[0]);
            return 2;
        }
    }
    if (config.ready_file == 0 || config.pid_file == 0 ||
            config.port_file == 0 || config.log_file == 0) {
        print_usage(argv[0]);
        return 2;
    }
    return run_server(&config);
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--describe") == 0) {
        printf("HAProxy ModSecurity SPOA production agent\n");
        printf("features: startup-loaded libmodsecurity rules, request phases, response headers, audit/decision logs; selected SPOP response-body inspection disabled\n");
        return 0;
    }
    if (argc >= 2 && strcmp(argv[1], "--serve") != 0) {
        return run_production_agent_command(argc, argv);
    }
    if (argc >= 2 && strcmp(argv[1], "--serve") == 0) {
        return run_legacy_server_command(argc, argv);
    }

    print_usage(argv[0]);
    return 2;
}

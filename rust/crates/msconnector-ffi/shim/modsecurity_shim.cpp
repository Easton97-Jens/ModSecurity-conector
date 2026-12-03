#include "modsecurity_shim.h"
#include <modsecurity/modsecurity.h>
#include <modsecurity/rules_set.h>
#include <modsecurity/transaction.h>
#include <modsecurity/intervention.h>
#include <cstdio>

struct MsShimEngine { modsecurity::ModSecurity *engine; };
struct MsShimRules { modsecurity::RulesSet *rules; };
struct MsShimTransaction { modsecurity::Transaction *transaction; };

extern "C" {

MsShimEngine *msc_shim_engine_new(void) {
    return new MsShimEngine{new modsecurity::ModSecurity()};
}

void msc_shim_engine_free(MsShimEngine *engine) {
    if (!engine) return;
    delete engine->engine;
    delete engine;
}

MsShimRules *msc_shim_rules_new(void) {
    return new MsShimRules{new modsecurity::RulesSet()};
}

int msc_shim_rules_add_file(MsShimRules *rules, const char *path, char *error, size_t error_len) {
    if (!rules || !path) return 0;
    if (rules->rules->loadFromUri(path) >= 0) return 1;
    if (error && error_len > 0) std::snprintf(error, error_len, "libmodsecurity rules load failed");
    return 0;
}

int msc_shim_rules_add_inline(MsShimRules *rules, const char *source, char *error, size_t error_len) {
    if (!rules || !source) return 0;
    if (rules->rules->load(source) >= 0) return 1;
    if (error && error_len > 0) std::snprintf(error, error_len, "libmodsecurity inline rules load failed");
    return 0;
}

void msc_shim_rules_free(MsShimRules *rules) {
    if (!rules) return;
    delete rules->rules;
    delete rules;
}

MsShimTransaction *msc_shim_transaction_new(MsShimEngine *engine, MsShimRules *rules, const char *id) {
    if (!engine || !rules || !id) return nullptr;
    auto *transaction = new modsecurity::Transaction(engine->engine, rules->rules, id, nullptr);
    return new MsShimTransaction{transaction};
}

void msc_shim_transaction_free(MsShimTransaction *transaction) {
    if (!transaction) return;
    delete transaction->transaction;
    delete transaction;
}

int msc_shim_process_connection(
    MsShimTransaction *transaction,
    const char *client_ip,
    int client_port,
    const char *server_ip,
    int server_port) {
    if (!transaction || !client_ip || !server_ip ||
        client_port < 0 || client_port > 65535 ||
        server_port < 0 || server_port > 65535) {
        return -1;
    }
    return transaction->transaction->processConnection(
        client_ip, client_port, server_ip, server_port);
}

int msc_shim_process_uri(MsShimTransaction *transaction, const char *uri, const char *method, const char *http_version) {
    if (!transaction || !uri || !method) return -1;
    return transaction->transaction->processURI(
        uri,
        method,
        http_version ? http_version : "1.1");
}

int msc_shim_add_request_header(MsShimTransaction *transaction, const char *name, const char *value) {
    if (!transaction || !name || !value) return -1;
    return transaction->transaction->addRequestHeader(name, value);
}

int msc_shim_process_request_headers(MsShimTransaction *transaction) {
    return transaction ? transaction->transaction->processRequestHeaders() : -1;
}
int msc_shim_append_request_body(MsShimTransaction *transaction, const uint8_t *data, size_t len) {
    return transaction ? transaction->transaction->appendRequestBody(data, len) : -1;
}
int msc_shim_finish_request_body(MsShimTransaction *transaction) {
    return transaction ? transaction->transaction->processRequestBody() : -1;
}
int msc_shim_process_response_headers(MsShimTransaction *transaction, int status) {
    return transaction ? transaction->transaction->processResponseHeaders(status, "HTTP/1.1") : -1;
}
int msc_shim_add_response_header(MsShimTransaction *transaction, const char *name, const char *value) {
    if (!transaction || !name || !value) return -1;
    return transaction->transaction->addResponseHeader(name, value);
}
int msc_shim_append_response_body(MsShimTransaction *transaction, const uint8_t *data, size_t len) {
    return transaction ? transaction->transaction->appendResponseBody(data, len) : -1;
}
int msc_shim_finish_response_body(MsShimTransaction *transaction) {
    return transaction ? transaction->transaction->processResponseBody() : -1;
}
int msc_shim_process_logging(MsShimTransaction *transaction) {
    return transaction ? transaction->transaction->processLogging() : -1;
}
int msc_shim_disruptive_status(MsShimTransaction *transaction) {
    if (!transaction) return 0;
    modsecurity::ModSecurityIntervention intervention;
    modsecurity::intervention::clean(&intervention);
    if (!transaction->transaction->intervention(&intervention)) return 0;
    int status = intervention.status;
    modsecurity::intervention::free(&intervention);
    return status;
}

}

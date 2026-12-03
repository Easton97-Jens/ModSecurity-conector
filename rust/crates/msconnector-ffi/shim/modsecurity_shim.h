#pragma once
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MsShimEngine MsShimEngine;
typedef struct MsShimRules MsShimRules;
typedef struct MsShimTransaction MsShimTransaction;

MsShimEngine *msc_shim_engine_new(void);
void msc_shim_engine_free(MsShimEngine *engine);
MsShimRules *msc_shim_rules_new(void);
int msc_shim_rules_add_file(MsShimRules *rules, const char *path, char *error, size_t error_len);
int msc_shim_rules_add_inline(MsShimRules *rules, const char *source, char *error, size_t error_len);
void msc_shim_rules_free(MsShimRules *rules);
MsShimTransaction *msc_shim_transaction_new(MsShimEngine *engine, MsShimRules *rules, const char *id);
void msc_shim_transaction_free(MsShimTransaction *transaction);
int msc_shim_process_connection(
    MsShimTransaction *transaction,
    const char *client_ip,
    int client_port,
    const char *server_ip,
    int server_port);
int msc_shim_process_uri(MsShimTransaction *transaction, const char *uri, const char *method, const char *http_version);
int msc_shim_add_request_header(MsShimTransaction *transaction, const char *name, const char *value);
int msc_shim_process_request_headers(MsShimTransaction *transaction);
int msc_shim_append_request_body(MsShimTransaction *transaction, const uint8_t *data, size_t len);
int msc_shim_finish_request_body(MsShimTransaction *transaction);
int msc_shim_process_response_headers(MsShimTransaction *transaction, int status);
int msc_shim_add_response_header(MsShimTransaction *transaction, const char *name, const char *value);
int msc_shim_append_response_body(MsShimTransaction *transaction, const uint8_t *data, size_t len);
int msc_shim_finish_response_body(MsShimTransaction *transaction);
int msc_shim_process_logging(MsShimTransaction *transaction);
int msc_shim_disruptive_status(MsShimTransaction *transaction);

#ifdef __cplusplus
}
#endif

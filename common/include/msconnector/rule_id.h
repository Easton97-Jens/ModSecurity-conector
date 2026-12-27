/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_RULE_ID_H
#define MSCONNECTOR_RULE_ID_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
int msconnector_rule_id_copy(const char *value, char *out, size_t out_len);
/* Parse the complete native libModSecurity RuleMessage metadata record.
 * Returns 1 for an unambiguous ID, 0 when no record is present, and -1 for
 * malformed/ambiguous records or insufficient output capacity. Every
 * non-success leaves an empty string; free-text and bare ID snippets are
 * unknown. */
int msconnector_rule_id_extract_from_message(const char *message, char *out, size_t out_len);
/* Select the rule ID of one intervention from the engine's own numeric list,
 * oldest first. The newest entry is accepted only when the message names it
 * and names no other listed rule. Returns 1 for that ID, 0 when the message
 * does not name the newest rule, and -1 for ambiguous or unusable input. */
int msconnector_rule_id_select_engine_id(const char *message,
    const int64_t *ids, size_t count, char *out, size_t out_len);
int msconnector_rule_id_validate(const char *value);

/* Bound for the engine list read below. More rule messages than this keep the
 * parser result. */
#define MSCONNECTOR_RULE_ID_ENGINE_LIST_MAX 256U

/* Rule ID of an intervention message. The strict parser decides first. When
 * it finds a record that is malformed or ambiguous, libModSecurity v3.0.18 or
 * newer can still name the rule without parsing text. Include the engine
 * headers before this file to enable that step; `transaction` is the native
 * engine transaction and may be NULL. */
static inline int msconnector_rule_id_extract_for_transaction(
    const void *transaction, const char *message, char *out, size_t out_len)
{
    int result = msconnector_rule_id_extract_from_message(message, out, out_len);

#if defined(MODSECURITY_VERSION_NUM) && MODSECURITY_VERSION_NUM >= 30180100
    if (result < 0 && transaction != NULL) {
        const Transaction *native = (const Transaction *)transaction;
        const size_t count = msc_get_rules_messages_size(native);
        int64_t ids[MSCONNECTOR_RULE_ID_ENGINE_LIST_MAX];

        if (count > 0U && count <= MSCONNECTOR_RULE_ID_ENGINE_LIST_MAX &&
            msc_get_rules_messages_rule_ids(native, ids, count) == count &&
            msconnector_rule_id_select_engine_id(message, ids, count, out,
                out_len) > 0) {
            result = 1;
        }
    }
#else
    (void)transaction;
#endif
    return result;
}
#ifdef __cplusplus
}
#endif
#endif

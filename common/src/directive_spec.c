/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/directive_spec.h"
#include "msconnector/directives.h"
#include <string.h>

const msconnector_directive_spec msconnector_directive_spec_table[MSCONNECTOR_DIRECTIVE_SPEC_COUNT] = {
    {MSCONNECTOR_DIRECTIVE_MODSECURITY, MSCONNECTOR_DIRECTIVE_VALUE_BOOL, "off", "on|off", "Enable or disable connector processing."},
    {MSCONNECTOR_DIRECTIVE_RULES, MSCONNECTOR_DIRECTIVE_VALUE_STRING, 0, 0, "Inline rules text."},
    {MSCONNECTOR_DIRECTIVE_RULES_FILE, MSCONNECTOR_DIRECTIVE_VALUE_PATH, 0, 0, "Rules file path."},
    {MSCONNECTOR_DIRECTIVE_RULES_REMOTE, MSCONNECTOR_DIRECTIVE_VALUE_STRING, 0, "key url", "Rejected: remote rule loading is disabled by the common security policy."},
    {MSCONNECTOR_DIRECTIVE_TRANSACTION_ID, MSCONNECTOR_DIRECTIVE_VALUE_STRING, 0, 0, "Static transaction ID."},
    {MSCONNECTOR_DIRECTIVE_TRANSACTION_ID_EXPR, MSCONNECTOR_DIRECTIVE_VALUE_STRING, 0, 0, "Connector-parsed transaction ID expression."},
    {MSCONNECTOR_DIRECTIVE_PHASE4_MODE, MSCONNECTOR_DIRECTIVE_VALUE_ENUM, "off", "off|safe|strict", "Response-body intervention policy; off preserves native connector handling."},
    {MSCONNECTOR_DIRECTIVE_PHASE4_LOG, MSCONNECTOR_DIRECTIVE_VALUE_PATH, 0, 0, "Phase 4 log path."},
    {MSCONNECTOR_DIRECTIVE_LATE_INTERVENTION_TIMEOUT, MSCONNECTOR_DIRECTIVE_VALUE_SIZE, "0", "0|positive milliseconds", "Optional host-side late-intervention budget in milliseconds."},
    {MSCONNECTOR_DIRECTIVE_USE_ERROR_LOG, MSCONNECTOR_DIRECTIVE_VALUE_BOOL, "on", "on|off", "Use connector error log."}
};

const msconnector_directive_spec *msconnector_directive_specs(void) {
    return msconnector_directive_spec_table;
}

size_t msconnector_directive_spec_count(void) {
    return MSCONNECTOR_DIRECTIVE_SPEC_COUNT;
}

const msconnector_directive_spec *msconnector_directive_spec_find(const char *name) {
    if (name == 0) {
        return 0;
    }

    for (size_t index = 0; index < msconnector_directive_spec_count(); ++index) {
        if (strcmp(msconnector_directive_spec_table[index].name, name) == 0) {
            return &msconnector_directive_spec_table[index];
        }
    }

    return 0;
}

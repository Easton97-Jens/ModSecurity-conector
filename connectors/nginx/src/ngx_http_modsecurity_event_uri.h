/* SPDX-License-Identifier: Apache-2.0 */
#ifndef NGX_HTTP_MODSECURITY_EVENT_URI_H
#define NGX_HTTP_MODSECURITY_EVENT_URI_H

#include "msconnector/event.h"

/* Project ONLY URI metadata at the NGX producer, before the strict Common
 * serializer. Common owns the representation, so JSONL, the integrity chain
 * and every connector shorten a URI in the same way. Other original fields are
 * copied unchanged and still fail closed. */
static inline int
ngx_http_modsecurity_bounded_event_uri(const msconnector_event *source,
    msconnector_event *projected, char *uri, size_t uri_size)
{
    if (uri_size != MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE) {
        return 0;
    }
    return msconnector_event_copy_with_bounded_uri(source, projected, uri, uri_size);
}

#endif

/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Holds the request body until Phase 2 is decided.
 *
 * MODSECURITY_IN inspects the body while it is read and decides Phase 2 at the
 * end of the body. A handler such as mod_proxy forwards what it has read by
 * then. This file therefore reads the complete body before any handler runs
 * and keeps it: small bodies in memory, larger ones in a temporary file. After
 * Phase 2 allowed the request, the handler reads the same bytes from here.
 *
 * LimitRequestBody bounds the size of the kept body, see request_hold_limit().
 */

#include "msc_request_hold.h"
#include "http_core.h"
#include "http_log.h"
#include "http_protocol.h"
#include "util_filter.h"

#include <apr_buckets.h>
#include <apr_file_io.h>
#include <apr_strings.h>

APLOG_USE_MODULE(security3);

#define MSC_REQUEST_HOLD_FILTER "MODSECURITY_HOLD"

/* Keep at most this many body bytes in memory. */
#define MSC_REQUEST_HOLD_MEMORY ((apr_size_t)65536U)

/* Default of LimitRequestBody since Apache 2.4.54. */
#define MSC_REQUEST_HOLD_DEFAULT_LIMIT ((apr_off_t)1073741824)

typedef struct
{
    /* The bytes that are kept in memory; after the end of the body all kept
     * data, followed by EOS. */
    apr_bucket_brigade *body;
    apr_size_t memory_bytes;
    apr_file_t *file;
    apr_off_t file_bytes;
    /* Largest body that is kept; 0 means no limit. */
    apr_off_t limit;
    /* The body is complete and Phase 2 allowed it. */
    int released;
} msc_request_hold;


/* Move the bytes in memory to the temporary file. The file is private to this
 * user and disappears with the request. */
static apr_status_t request_hold_spill(request_rec *r, msc_request_hold *hold)
{
    apr_status_t rc;

    if (hold->file == NULL)
    {
        const char *directory = NULL;
        char *name;

        rc = apr_temp_dir_get(&directory, r->pool);
        if (rc != APR_SUCCESS)
        {
            return rc;
        }
        name = apr_pstrcat(r->pool, directory, "/modsecurity-body.XXXXXX",
            NULL);
        rc = apr_file_mktemp(&hold->file, name, 0, r->pool);
        if (rc != APR_SUCCESS)
        {
            hold->file = NULL;
            return rc;
        }
    }
    while (!APR_BRIGADE_EMPTY(hold->body))
    {
        apr_bucket *bucket = APR_BRIGADE_FIRST(hold->body);
        const char *data = NULL;
        apr_size_t length = 0;

        rc = apr_bucket_read(bucket, &data, &length, APR_BLOCK_READ);
        if (rc == APR_SUCCESS && length > 0)
        {
            rc = apr_file_write_full(hold->file, data, length, NULL);
        }
        if (rc != APR_SUCCESS)
        {
            return rc;
        }
        hold->file_bytes += (apr_off_t)length;
        apr_bucket_delete(bucket);
    }
    hold->memory_bytes = 0;
    return APR_SUCCESS;
}


/*
 * Apache applies LimitRequestBody while the body is read, except to proxied
 * requests: their body is normally forwarded and not kept. Because it is kept
 * here, a proxied request gets a limit too. It is never lower than the default
 * of Apache, so that a small limit for local content stays without effect on
 * proxied requests, as documented by Apache.
 */
static apr_off_t request_hold_limit(const request_rec *r)
{
    apr_off_t limit = ap_get_limit_req_body(r);

    if (r->proxyreq != PROXYREQ_NONE && limit > 0 &&
        limit < MSC_REQUEST_HOLD_DEFAULT_LIMIT)
    {
        limit = MSC_REQUEST_HOLD_DEFAULT_LIMIT;
    }
    return limit;
}


/* Returns DECLINED when the data is kept and an HTTP status otherwise. */
static int request_hold_store(request_rec *r, msc_request_hold *hold,
    const char *data, apr_size_t length)
{
    apr_off_t kept = hold->file_bytes + (apr_off_t)hold->memory_bytes;
    apr_status_t rc;

    if (length == 0)
    {
        return DECLINED;
    }
    if (hold->limit > 0 && (apr_off_t)length > hold->limit - kept)
    {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: request body is larger than the limit of %"
            APR_OFF_T_FMT " bytes", hold->limit);
        return HTTP_REQUEST_ENTITY_TOO_LARGE;
    }
    /* Copying compacts a body that arrives in many tiny chunks. */
    rc = apr_brigade_write(hold->body, NULL, NULL, data, length);
    if (rc == APR_SUCCESS)
    {
        hold->memory_bytes += length;
        if (hold->memory_bytes > MSC_REQUEST_HOLD_MEMORY)
        {
            rc = request_hold_spill(r, hold);
        }
    }
    if (rc != APR_SUCCESS)
    {
        ap_log_rerror(APLOG_MARK, APLOG_ERR, rc, r,
            "ModSecurity: could not hold the request body");
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    return DECLINED;
}


/*
 * Keep the data of one brigade. Sets *complete at the end of the body and
 * *status when the data cannot be kept. Returns a failure to read the data.
 */
static apr_status_t request_hold_take(const msc_t *msr, request_rec *r,
    msc_request_hold *hold, apr_bucket_brigade *input, int *complete,
    int *status)
{
    while (!APR_BRIGADE_EMPTY(input) && *status == DECLINED)
    {
        apr_bucket *bucket = APR_BRIGADE_FIRST(input);
        const char *data = NULL;
        apr_size_t length = 0;

        if (APR_BUCKET_IS_EOS(bucket))
        {
            *complete = 1;
            return APR_SUCCESS;
        }
        if (!APR_BUCKET_IS_METADATA(bucket))
        {
            apr_status_t rc = apr_bucket_read(bucket, &data, &length,
                APR_BLOCK_READ);

            if (rc != APR_SUCCESS)
            {
                return rc;
            }
            /* A body that is already refused is only read to its end. */
            if (!msr->request_intervention_pending)
            {
                *status = request_hold_store(r, hold, data, length);
            }
        }
        apr_bucket_delete(bucket);
    }
    return APR_SUCCESS;
}


/* Returns DECLINED when the body is complete and allowed. */
static int request_hold_fill(ap_filter_t *f, const msc_t *msr,
    msc_request_hold *hold)
{
    request_rec *r = f->r;
    apr_bucket_brigade *input = apr_brigade_create(r->pool,
        r->connection->bucket_alloc);
    int complete = 0;
    int status = DECLINED;

    while (!complete && status == DECLINED)
    {
        /* MODSECURITY_IN is below this filter. It has decided Phase 2 when it
         * returns EOS, and it has answered the client itself when it returns
         * AP_FILTER_ERROR. */
        apr_status_t rc = ap_get_brigade(f->next, input, AP_MODE_READBYTES,
            APR_BLOCK_READ, HUGE_STRING_LEN);

        /* A blocking read never succeeds without data. */
        if (rc == APR_SUCCESS && APR_BRIGADE_EMPTY(input))
        {
            rc = APR_EGENERAL;
        }
        if (rc == APR_SUCCESS)
        {
            rc = request_hold_take(msr, r, hold, input, &complete, &status);
        }
        if (rc != APR_SUCCESS)
        {
            status = ap_map_http_request_error(rc, HTTP_BAD_REQUEST);
        }
        apr_brigade_cleanup(input);
    }
    apr_brigade_destroy(input);
    if (status == DECLINED &&
        (!msr->request_body_processed || msr->request_intervention_pending))
    {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: request body ended without a Phase 2 decision");
        status = HTTP_INTERNAL_SERVER_ERROR;
    }
    return status;
}


static apr_status_t request_hold_release(request_rec *r,
    msc_request_hold *hold)
{
    if (hold->file != NULL)
    {
        /* The rest in memory follows the bytes in the file. */
        apr_status_t rc = request_hold_spill(r, hold);

        if (rc != APR_SUCCESS)
        {
            ap_log_rerror(APLOG_MARK, APLOG_ERR, rc, r,
                "ModSecurity: could not hold the request body");
            return rc;
        }
        apr_brigade_insert_file(hold->body, hold->file, 0, hold->file_bytes,
            r->pool);
    }
    APR_BRIGADE_INSERT_TAIL(hold->body,
        apr_bucket_eos_create(r->connection->bucket_alloc));
    hold->released = 1;
    return APR_SUCCESS;
}


int msc_hold_request_body(const msc_t *msr, request_rec *r)
{
    msc_request_hold *hold = apr_pcalloc(r->pool, sizeof(*hold));
    ap_filter_t *f;
    int status;

    hold->body = apr_brigade_create(r->pool, r->connection->bucket_alloc);
    hold->limit = request_hold_limit(r);
    f = ap_add_input_filter(MSC_REQUEST_HOLD_FILTER, hold, r, r->connection);
    if (f == NULL)
    {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: unable to install the request body hold");
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    status = request_hold_fill(f, msr, hold);
    if (status == DECLINED && request_hold_release(r, hold) != APR_SUCCESS)
    {
        status = HTTP_INTERNAL_SERVER_ERROR;
    }
    if (status != DECLINED)
    {
        /* None of the kept bytes may be read any more. */
        apr_brigade_cleanup(hold->body);
        ap_remove_input_filter(f);
    }
    return status;
}


/* Move or copy the first bytes of the held body, and EOS when it follows. */
static apr_status_t request_hold_read_bytes(msc_request_hold *hold,
    apr_bucket_brigade *output, apr_off_t bytes, int keep)
{
    apr_bucket *bucket;
    apr_bucket *stop = NULL;
    apr_status_t rc = apr_brigade_partition(hold->body, bytes, &stop);

    /* APR_INCOMPLETE only says that fewer bytes are left. */
    if (rc != APR_SUCCESS && rc != APR_INCOMPLETE)
    {
        return rc;
    }
    if (stop != APR_BRIGADE_SENTINEL(hold->body) && APR_BUCKET_IS_EOS(stop))
    {
        stop = APR_BUCKET_NEXT(stop);
    }
    bucket = APR_BRIGADE_FIRST(hold->body);
    while (bucket != stop)
    {
        apr_bucket *next = APR_BUCKET_NEXT(bucket);
        apr_bucket *result = bucket;

        if (keep)
        {
            rc = apr_bucket_copy(bucket, &result);
            if (rc != APR_SUCCESS)
            {
                return rc;
            }
        }
        else
        {
            APR_BUCKET_REMOVE(bucket);
        }
        APR_BRIGADE_INSERT_TAIL(output, result);
        bucket = next;
    }
    return APR_SUCCESS;
}


static apr_status_t request_hold_filter(ap_filter_t *f,
    apr_bucket_brigade *output, ap_input_mode_t mode, apr_read_type_e block,
    apr_off_t bytes)
{
    msc_request_hold *hold = f->ctx;
    apr_status_t rc = APR_SUCCESS;

    if (!hold->released)
    {
        /* The request ends without a handler and Apache drops the rest of the
         * body, so that the connection can be used again. */
        return ap_get_brigade(f->next, output, mode, block, bytes);
    }
    switch (mode)
    {
        case AP_MODE_READBYTES:
            rc = request_hold_read_bytes(hold, output, bytes, 0);
            break;
        case AP_MODE_SPECULATIVE:
            rc = request_hold_read_bytes(hold, output, bytes, 1);
            break;
        case AP_MODE_GETLINE:
            rc = apr_brigade_split_line(output, hold->body, block,
                HUGE_STRING_LEN);
            break;
        case AP_MODE_EXHAUSTIVE:
            APR_BRIGADE_CONCAT(output, hold->body);
            break;
        case AP_MODE_EATCRLF:
        case AP_MODE_INIT:
        default:
            return ap_get_brigade(f->next, output, mode, block, bytes);
    }
    if (APR_BRIGADE_EMPTY(hold->body))
    {
        /* EOS was handed over. Later reads get the answer of the host. */
        ap_remove_input_filter(f);
    }
    return rc;
}


void msc_register_request_hold(void)
{
    /* Above MODSECURITY_IN and the other content filters, below the resource
     * filters that a handler or its configuration adds. */
    ap_register_input_filter(MSC_REQUEST_HOLD_FILTER, request_hold_filter,
        NULL, AP_FTYPE_CONTENT_SET - 1);
}

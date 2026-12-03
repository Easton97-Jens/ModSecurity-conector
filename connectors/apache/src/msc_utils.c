/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Derived from ModSecurity-apache
 * (https://github.com/owasp-modsecurity/ModSecurity-apache) and modified for
 * ModSecurity-conector. Upstream notices below are retained; see
 * licenses/apache/ORIGIN.md and connectors/apache/SOURCE_MAP.json.
 */

#include "msc_utils.h"



void msc_discard_response_brigade(msc_t *msr)
{
    if (msr == NULL)
    {
        return;
    }
    if (msr->response_brigade != NULL)
    {
        apr_brigade_cleanup(msr->response_brigade);
        msr->response_brigade = NULL;
    }
    msr->response_brigade_bucket_count = 0U;
}



/*
 * The primary request owns a native transaction for the lifetime of its
 * request pool.  Redirect and subrequest lookup updates msr->r, so cleanup
 * must use the captured owner_request rather than the mutable current
 * request.  Clear every stored native reference before the non-idempotent
 * libmodsecurity destroy call so repeated cleanup cannot double free it.
 */
apr_status_t msc_cleanup_request_transaction(void *data)
{
    msc_t *msr = (msc_t *)data;
    Transaction *transaction;
    request_rec *owner_request;

    if (msr == NULL)
    {
        return APR_SUCCESS;
    }

    msc_discard_response_brigade(msr);
    if (msr->contract_initialized)
    {
        (void)msconnector_transaction_contract_cleanup(&msr->contract, 0U);
        msr->contract_initialized = 0;
    }
    transaction = msr->t;
    owner_request = msr->owner_request;
    msr->t = NULL;
    msr->owner_request = NULL;

    if (owner_request != NULL && owner_request->request_config != NULL)
    {
        ap_set_module_config(owner_request->request_config, &security3_module,
            NULL);
    }

    if (transaction != NULL)
    {
        msc_transaction_cleanup(transaction);
    }

    return APR_SUCCESS;
}


/*
 * Build an error brigade and send it to an explicitly selected output
 * destination.  Input and output filters have distinct chains in Apache;
 * callers must never pass an input-filter `next` pointer to
 * ap_pass_brigade().
 */
static apr_status_t pass_error_bucket(ap_filter_t *f, int status,
    ap_filter_t *destination)
{
    apr_bucket_brigade *brigade = NULL;
    apr_bucket *bucket = NULL;

    /* Keep Apache's request state consistent with the error bucket.  An
     * input-filter failure is otherwise reduced to the core's generic 400
     * while it drains the body, even though libmodsecurity selected a
     * concrete disruptive status (for example the Phase-2 403). */
    f->r->status = status;
    f->r->status_line = ap_get_status_line(status);

    brigade = apr_brigade_create(f->r->pool, f->r->connection->bucket_alloc);
    if (brigade == NULL)
    {
        return APR_EGENERAL;
    }

    bucket = ap_bucket_error_create(status, NULL, f->r->pool,
        f->r->connection->bucket_alloc);
    if (bucket == NULL)
    {
        return APR_EGENERAL;
    }

    APR_BRIGADE_INSERT_TAIL(brigade, bucket);

    bucket = apr_bucket_eos_create(f->r->connection->bucket_alloc);
    if (bucket == NULL)
    {
        return APR_EGENERAL;
    }

    APR_BRIGADE_INSERT_TAIL(brigade, bucket);

    return ap_pass_brigade(destination, brigade);
}


/**
 * Sends a brigade with an error bucket down an output filter's remaining
 * output chain.
 */
apr_status_t send_error_bucket(const msc_t *msr, ap_filter_t *f, int status)
{
    (void)msr;

    (void)pass_error_bucket(f, status, f->next);

    /* NOTE:
     * It may not matter what we do from the filter as it may be too
     * late to even generate an error (already sent to client).  Nick Kew
     * recommends to return APR_EGENERAL in hopes that the handler in control
     * will notice and do The Right Thing.  So, that is what we do now.
     */
    return APR_EGENERAL;
}

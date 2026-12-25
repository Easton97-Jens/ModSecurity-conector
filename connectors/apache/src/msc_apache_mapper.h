/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSC_APACHE_MAPPER_H
#define MSC_APACHE_MAPPER_H

#include <stddef.h>
#include "httpd.h"
#include "msconnector/request.h"
#include "msconnector/request_mapper_contract.h"
#include "msconnector/response.h"
#include "msconnector/response_mapper_contract.h"

/* The request target that rules see: the path and the query, also when the
 * client sent the absolute form "http://host/path". */
const char *msc_apache_request_target(request_rec *r);

/* Address and port at which Apache accepted the connection. */
const char *msc_apache_local_address(const request_rec *r);
int msc_apache_local_port(const request_rec *r);

int msc_apache_map_request(
    request_rec *r,
    const msconnector_request_mapper_contract *contract,
    msconnector_request *out,
    char *error,
    size_t error_len);

int msc_apache_map_response(
    request_rec *r,
    const msconnector_response_mapper_contract *contract,
    msconnector_response *out,
    char *error,
    size_t error_len);

#endif

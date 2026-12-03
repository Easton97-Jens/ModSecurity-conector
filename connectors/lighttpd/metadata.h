/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_LIGHTTPD_METADATA_H
#define MSCONNECTOR_LIGHTTPD_METADATA_H

#include "msconnector/adapter_metadata.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef msconnector_adapter_metadata msconnector_lighttpd_adapter_metadata;

msconnector_origin msconnector_lighttpd_adapter_origin(void);
const msconnector_lighttpd_adapter_metadata *msconnector_lighttpd_adapter_metadata_get(void);

#ifdef __cplusplus
}
#endif

#endif

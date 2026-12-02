/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_ENVOY_BRIDGE_H
#define MSCONNECTOR_ENVOY_BRIDGE_H

#include "msconnector/intervention.h"
#include "msconnector/request.h"
#include "msconnector/status.h"
#include "msconnector/transaction.h"

#ifdef __cplusplus
extern "C" {
#endif

#define MSCONNECTOR_ENVOY_BRIDGE_BLOCK_HEADER "x-msconnector-block"
#define MSCONNECTOR_ENVOY_BRIDGE_BLOCK_QUERY "msconnector_block=1"

typedef msconnector_decision msconnector_envoy_bridge_decision;

msconnector_envoy_bridge_decision msconnector_envoy_bridge_evaluate(
    const msconnector_request *request);

#ifdef __cplusplus
}
#endif

#endif

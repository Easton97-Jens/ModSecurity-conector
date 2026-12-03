// SPDX-License-Identifier: Apache-2.0

//go:build !linux
// +build !linux

package response_observer

import "net"

func verifyResponseCompanionPeer(_ net.Conn, _ int, _ int) error {
	return errUnsupportedResponseCompanionPeer
}

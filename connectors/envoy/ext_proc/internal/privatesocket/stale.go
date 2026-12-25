// SPDX-License-Identifier: Apache-2.0

// Package privatesocket prepares pathnames for private Unix listeners.
package privatesocket

import (
	"errors"
	"fmt"
	"os"
	"syscall"
)

// RemoveStale removes the socket that a crashed process left at path, so that
// a restarted service can listen again. The caller must have verified that only
// the effective user can write to the parent directory.
//
// It removes nothing but a socket of that user on which no process listens:
// connect reports ECONNREFUSED only then. A live listener, even one with a full
// backlog, and every other file stay in place and yield an error.
func RemoveStale(path string) error {
	before, err := os.Lstat(path)
	if errors.Is(err, os.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	owner, ok := before.Sys().(*syscall.Stat_t)
	if !ok || before.Mode()&os.ModeSocket == 0 || owner.Uid != uint32(os.Geteuid()) {
		return fmt.Errorf("private UDS path already exists")
	}
	probe, err := syscall.Socket(syscall.AF_UNIX, syscall.SOCK_STREAM|syscall.SOCK_NONBLOCK|syscall.SOCK_CLOEXEC, 0)
	if err != nil {
		return err
	}
	err = syscall.Connect(probe, &syscall.SockaddrUnix{Name: path})
	_ = syscall.Close(probe)
	if !errors.Is(err, syscall.ECONNREFUSED) {
		return fmt.Errorf("private UDS path is in use")
	}
	after, err := os.Lstat(path)
	if err != nil || !os.SameFile(before, after) {
		return fmt.Errorf("private UDS path changed during setup")
	}
	return os.Remove(path)
}

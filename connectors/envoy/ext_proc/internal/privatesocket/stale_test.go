// SPDX-License-Identifier: Apache-2.0

package privatesocket

import (
	"net"
	"os"
	"path/filepath"
	"testing"
)

func TestRemoveStale(t *testing.T) {
	directory := t.TempDir()
	path := filepath.Join(directory, "service.sock")
	if err := RemoveStale(path); err != nil {
		t.Fatalf("missing path: %v", err)
	}

	listener, err := net.ListenUnix("unix", &net.UnixAddr{Name: path, Net: "unix"})
	if err != nil {
		t.Fatal(err)
	}
	if err := RemoveStale(path); err == nil {
		t.Fatal("a live listener must keep its path")
	}
	// Closing without unlinking leaves the same state as a crash.
	listener.SetUnlinkOnClose(false)
	if err := listener.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Lstat(path); err != nil {
		t.Fatalf("leftover socket is missing: %v", err)
	}
	link := filepath.Join(directory, "link.sock")
	if err := os.Symlink(path, link); err != nil {
		t.Fatal(err)
	}
	if err := RemoveStale(link); err == nil {
		t.Fatal("a symlink must stay in place")
	}
	if err := RemoveStale(path); err != nil {
		t.Fatalf("leftover socket: %v", err)
	}
	if _, err := os.Lstat(path); !os.IsNotExist(err) {
		t.Fatalf("leftover socket still exists: %v", err)
	}

	if err := os.WriteFile(path, []byte("data"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := RemoveStale(path); err == nil {
		t.Fatal("a regular file must stay in place")
	}
}

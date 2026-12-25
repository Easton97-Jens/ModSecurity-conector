// SPDX-License-Identifier: Apache-2.0

package main

import (
	"crypto/rand"
	"errors"
	"flag"
	"fmt"
	"net"
	"os"
	"os/signal"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"syscall"
	"time"

	"github.com/Easton97-Jens/ModSecurity-conector/connectors/envoy/ext_proc/internal/privatesocket"
	"github.com/Easton97-Jens/ModSecurity-conector/connectors/envoy/ext_proc/internal/responseobserver"
	extprocv3 "github.com/envoyproxy/go-control-plane/envoy/service/ext_proc/v3"
	"golang.org/x/sys/unix"
	"google.golang.org/grpc"
)

const (
	responseObserverMaxRecvMessageBytes = (1 << 20) + (64 << 10)
	responseObserverMaxSendMessageBytes = 64 << 10
	responseObserverMaxConnections      = 128
)

var (
	responseObserverGracefulStopTimeout     = 5 * time.Second
	errResponseObserverGracefulStopTimedOut = errors.New("response observer graceful shutdown timed out")
)

type syscallConnProvider interface {
	SyscallConn() (syscall.RawConn, error)
}

// newResponseObserverGRPCServer keeps the gRPC ingress bound aligned with the
// bounded one-MiB response body accepted by the observer. The additional
// 64-KiB headroom covers the protobuf envelope and bounded metadata without
// turning the private UDS endpoint into an unbounded input path.
func newResponseObserverGRPCServer(service extprocv3.ExternalProcessorServer) *grpc.Server {
	server := grpc.NewServer(
		grpc.MaxRecvMsgSize(responseObserverMaxRecvMessageBytes),
		grpc.MaxSendMsgSize(responseObserverMaxSendMessageBytes),
		grpc.MaxConcurrentStreams(responseobserver.DefaultMaxActiveStreams),
	)
	extprocv3.RegisterExternalProcessorServer(server, service)
	return server
}

func main() {
	listen := flag.String("listen", "/run/modsecurity/envoy-ext-proc-response-observer.sock", "private Envoy ext_proc UDS (parent must be mode 0700)")
	socket := flag.String("socket", "/run/modsecurity/envoy-ext-authz-companion.sock", "private response companion UDS")
	timeout := flag.Duration("timeout", 200*time.Millisecond, "per-operation UDS deadline")
	expectedPeerUID := flag.Int("expected-companion-uid", os.Geteuid(), "expected response companion Linux UID")
	expectedPeerGID := flag.Int("expected-companion-gid", os.Getegid(), "expected response companion Linux GID")
	flag.Parse()
	service, err := responseobserver.New(responseobserver.Config{
		SocketPath:      *socket,
		Timeout:         *timeout,
		ExpectedPeerUID: expectedPeerUID,
		ExpectedPeerGID: expectedPeerGID,
	})
	if err != nil {
		fmt.Fprintf(os.Stderr, "response observer: %v\n", err)
		os.Exit(2)
	}
	listener, err := secureListener(*listen)
	if err != nil {
		fmt.Fprintf(os.Stderr, "response observer listen: %v\n", err)
		os.Exit(1)
	}
	defer listener.Close()
	listener = newTrackedResponseObserverListener(listener)
	listener = &peerCredListener{Listener: listener, uid: os.Geteuid(), gid: os.Getegid()}
	server := newResponseObserverGRPCServer(service)
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM)
	defer signal.Stop(signals)
	if err := serveResponseObserver(server, listener, signals); err != nil {
		fmt.Fprintf(os.Stderr, "response observer serve: %v\n", err)
		_ = listener.Close()
		os.Exit(1)
	}
}

func serveResponseObserver(server *grpc.Server, listener net.Listener, signals <-chan os.Signal) error {
	serveErr := make(chan error, 1)
	go func() { serveErr <- server.Serve(listener) }()

	select {
	case err := <-serveErr:
		if err != nil && !errors.Is(err, grpc.ErrServerStopped) {
			go forceStopResponseObserver(server, listener)
			return err
		}
		return nil
	case <-signals:
		stopped := make(chan struct{})
		go func() {
			server.GracefulStop()
			close(stopped)
		}()
		timer := time.NewTimer(responseObserverGracefulStopTimeout)
		defer timer.Stop()
		select {
		case <-stopped:
			closeActiveResponseObserverConnections(listener)
			return nil
		case <-timer.C:
			// The binary exits through main after this terminal error. Keep the
			// force-stop work in flight so that a non-cooperative stream cannot
			// extend the configured graceful-stop deadline.
			go forceStopResponseObserver(server, listener)
			return errResponseObserverGracefulStopTimedOut
		}
	}
}

// forceStopResponseObserver marks the connection tracker closed before
// stopping accepts, then closes every tracked peer before stopping gRPC. This
// keeps a pre-handshake peer from holding the gRPC Serve wait group past the
// configured graceful-stop deadline.
func forceStopResponseObserver(server *grpc.Server, listener net.Listener) {
	closeActiveResponseObserverConnections(listener)
	_ = listener.Close()
	server.Stop()
}

func closeActiveResponseObserverConnections(listener net.Listener) {
	if closer, ok := listener.(responseObserverConnectionCloser); ok {
		closer.closeActiveConnections()
	}
}

type responseObserverConnectionCloser interface {
	closeActiveConnections()
}

type trackedResponseObserverListener struct {
	net.Listener
	mu          sync.Mutex
	connections map[*trackedResponseObserverConn]struct{}
	closing     bool
	accepted    chan struct{}
	acceptOnce  sync.Once
	closeOnce   sync.Once
	slots       chan struct{}
	closed      chan struct{}
}

func newTrackedResponseObserverListener(listener net.Listener) *trackedResponseObserverListener {
	return newTrackedResponseObserverListenerWithLimit(listener, responseObserverMaxConnections)
}

func newTrackedResponseObserverListenerWithLimit(listener net.Listener, limit int) *trackedResponseObserverListener {
	if limit < 1 {
		panic("response observer connection limit must be positive")
	}
	return &trackedResponseObserverListener{
		Listener:    listener,
		connections: make(map[*trackedResponseObserverConn]struct{}),
		slots:       make(chan struct{}, limit),
		closed:      make(chan struct{}),
	}
}

func (listener *trackedResponseObserverListener) Accept() (net.Conn, error) {
	select {
	case listener.slots <- struct{}{}:
	case <-listener.closed:
		return nil, net.ErrClosed
	}
	conn, err := listener.Listener.Accept()
	if err != nil {
		listener.releaseSlot()
		return nil, err
	}
	tracked := &trackedResponseObserverConn{Conn: conn, listener: listener}
	listener.mu.Lock()
	if listener.closing {
		listener.mu.Unlock()
		_ = conn.Close()
		listener.releaseSlot()
		return nil, net.ErrClosed
	}
	listener.connections[tracked] = struct{}{}
	listener.mu.Unlock()
	if listener.accepted != nil {
		listener.acceptOnce.Do(func() { close(listener.accepted) })
	}
	return tracked, nil
}

func (listener *trackedResponseObserverListener) Close() error {
	listener.closeActiveConnections()
	return listener.Listener.Close()
}

func (listener *trackedResponseObserverListener) closeActiveConnections() {
	listener.closeOnce.Do(func() { close(listener.closed) })
	listener.mu.Lock()
	listener.closing = true
	connections := make([]*trackedResponseObserverConn, 0, len(listener.connections))
	for connection := range listener.connections {
		connections = append(connections, connection)
	}
	listener.mu.Unlock()
	for _, connection := range connections {
		_ = connection.Close()
	}
}

func (listener *trackedResponseObserverListener) removeConnection(connection *trackedResponseObserverConn) {
	listener.mu.Lock()
	_, tracked := listener.connections[connection]
	if tracked {
		delete(listener.connections, connection)
	}
	listener.mu.Unlock()
	if tracked {
		listener.releaseSlot()
	}
}

func (listener *trackedResponseObserverListener) releaseSlot() {
	select {
	case <-listener.slots:
	default:
		panic("response observer connection slot underflow")
	}
}

type trackedResponseObserverConn struct {
	net.Conn
	listener  *trackedResponseObserverListener
	closeOnce sync.Once
}

func (conn *trackedResponseObserverConn) Close() error {
	err := conn.Conn.Close()
	conn.closeOnce.Do(func() { conn.listener.removeConnection(conn) })
	return err
}

func (conn *trackedResponseObserverConn) SyscallConn() (syscall.RawConn, error) {
	provider, ok := conn.Conn.(syscallConnProvider)
	if !ok {
		return nil, fmt.Errorf("private UDS connection has no syscall control")
	}
	return provider.SyscallConn()
}

// peerCredListener enforces the private-process boundary for the UDS.
// Rejected peers are closed and never reach gRPC; this observer offers no TCP
// mode or fallback.
type peerCredListener struct {
	net.Listener
	uid, gid int
}

func (listener *peerCredListener) closeActiveConnections() {
	if closer, ok := listener.Listener.(responseObserverConnectionCloser); ok {
		closer.closeActiveConnections()
	}
}

func (listener *peerCredListener) Accept() (net.Conn, error) {
	for {
		conn, err := listener.Listener.Accept()
		if err != nil {
			return nil, err
		}
		if err := responseobserver.VerifyPeerCredentials(conn, listener.uid, listener.gid); err != nil {
			// Keep the local UDS trust boundary observable without disclosing a
			// request, response, or the opaque correlation capability.
			fmt.Fprintf(os.Stderr, "response observer rejected private UDS peer: %v\n", err)
			_ = conn.Close()
			continue
		}
		return conn, nil
	}
}

func secureListener(address string) (net.Listener, error) {
	if runtime.GOOS != "linux" {
		return nil, fmt.Errorf("private UDS listener requires Linux SO_PEERCRED")
	}
	if !filepath.IsAbs(address) || filepath.Clean(address) != address || strings.Contains(filepath.ToSlash(address), "/../") || strings.HasSuffix(filepath.ToSlash(address), "/..") {
		return nil, fmt.Errorf("private UDS path must be absolute, normalized, and free of '..'")
	}
	info, err := os.Stat(filepath.Dir(address))
	if err != nil {
		return nil, fmt.Errorf("private UDS parent: %w", err)
	}
	if info.Mode().Perm() != 0700 {
		return nil, fmt.Errorf("private UDS parent must be mode 0700")
	}
	if resolved, err := filepath.EvalSymlinks(filepath.Dir(address)); err != nil || resolved != filepath.Dir(address) {
		return nil, fmt.Errorf("private UDS parent must be symlink-free and canonical")
	}
	if stat, ok := info.Sys().(*syscall.Stat_t); !ok || uint32(stat.Uid) != uint32(os.Geteuid()) {
		return nil, fmt.Errorf("private UDS parent must be owned by effective uid")
	}
	if err := privatesocket.RemoveStale(address); err != nil {
		return nil, err
	}
	parentFD, err := unix.Open(filepath.Dir(address), unix.O_PATH|unix.O_DIRECTORY|unix.O_NOFOLLOW|unix.O_CLOEXEC, 0)
	if err != nil {
		return nil, err
	}
	parentFile := os.NewFile(uintptr(parentFD), filepath.Dir(address))
	parentInfo, err := parentFile.Stat()
	if err != nil || !os.SameFile(info, parentInfo) {
		_ = parentFile.Close()
		return nil, fmt.Errorf("private UDS parent changed during setup")
	}
	parentIdentity, ok := parentInfo.Sys().(*syscall.Stat_t)
	if !ok || parentInfo.Mode().Perm() != 0700 || parentIdentity.Uid != uint32(os.Geteuid()) {
		_ = parentFile.Close()
		return nil, fmt.Errorf("private UDS pinned parent must remain private and owned by effective uid")
	}
	return bindOwnedResponseObserverListener(address, parentFile)
}

// bindOwnedResponseObserverListener owns the already validated parent descriptor.
func bindOwnedResponseObserverListener(address string, parentFile *os.File) (net.Listener, error) {
	parentFD := int(parentFile.Fd())
	retainParent := false
	defer func() {
		if !retainParent {
			_ = parentFile.Close()
		}
	}()
	// Linux has no bindat operation. Resolve the bind through the retained
	// directory descriptor so bind, identity capture and cleanup share one
	// namespace even if an ancestor or the configured parent is renamed.
	if len(address) >= len(unix.RawSockaddrUnix{}.Path) {
		return nil, fmt.Errorf("private UDS path exceeds Linux socket address limit")
	}
	// Bind a short, unpredictable unpublished name. Atomic no-replace publish
	// preserves every configured name supported by Linux's public UDS limit.
	temporaryName := ".observer-" + rand.Text()
	bindAddress := fmt.Sprintf("/proc/self/fd/%d/%s", parentFD, temporaryName)
	listener, err := net.Listen("unix", bindAddress)
	if err != nil {
		return nil, err
	}
	unixListener, ok := listener.(*net.UnixListener)
	if !ok {
		_ = listener.Close()
		return nil, fmt.Errorf("private UDS listener is not a Unix listener")
	}
	owned, err := ownBoundResponseObserverListener(unixListener, parentFile, address, temporaryName, openResponseObserverSocketIdentity)
	if err != nil {
		return nil, err
	}
	retainParent = true
	// chmod the retained inode, never the potentially redirected public path.
	if err := os.Chmod(fmt.Sprintf("/proc/self/fd/%d", owned.identityFile.Fd()), 0600); err != nil {
		return nil, errors.Join(err, owned.Close())
	}
	if err := unix.Renameat2(parentFD, temporaryName, parentFD, filepath.Base(address), unix.RENAME_NOREPLACE); err != nil {
		return nil, errors.Join(err, owned.Close())
	}
	owned.name = filepath.Base(address)
	return owned, nil
}

func openResponseObserverSocketIdentity(parentFD int, name string) (*os.File, error) {
	fd, err := unix.Openat(parentFD, name, unix.O_PATH|unix.O_NOFOLLOW|unix.O_CLOEXEC, 0)
	if err != nil {
		return nil, err
	}
	return os.NewFile(uintptr(fd), name), nil
}

func ownBoundResponseObserverListener(listener *net.UnixListener, parentFile *os.File, address, name string, openIdentity func(int, string) (*os.File, error)) (*ownedListener, error) {
	// Disable blind pathname cleanup before every fallible ownership check.
	listener.SetUnlinkOnClose(false)
	var identity unix.Stat_t
	if err := unix.Fstatat(int(parentFile.Fd()), name, &identity, unix.AT_SYMLINK_NOFOLLOW); err != nil {
		return nil, errors.Join(err, listener.Close(), parentFile.Close())
	}
	if identity.Mode&unix.S_IFMT != unix.S_IFSOCK {
		return nil, errors.Join(fmt.Errorf("private UDS socket identity unavailable"), listener.Close(), parentFile.Close())
	}
	owned := &ownedListener{Listener: listener, path: address, name: name, dev: identity.Dev, ino: identity.Ino, parentFile: parentFile}
	fail := func(err error) (*ownedListener, error) {
		// Remove only the checked original entry while the bound listener is
		// still open. An identity-pin failure must not leave our temporary
		// socket, nor allow Close to unlink a replacement without inspection.
		cleanupErr := owned.removeOwnPath()
		if owned.identityFile != nil {
			cleanupErr = errors.Join(cleanupErr, owned.identityFile.Close())
		}
		return nil, errors.Join(err, cleanupErr, listener.Close(), parentFile.Close())
	}
	var err error
	owned.identityFile, err = openIdentity(int(parentFile.Fd()), name)
	if err != nil {
		return fail(err)
	}
	st, err := owned.identityFile.Stat()
	if err != nil {
		return fail(err)
	}
	pinned, ok := st.Sys().(*syscall.Stat_t)
	if !ok || st.Mode()&os.ModeSocket == 0 || pinned.Dev != owned.dev || pinned.Ino != owned.ino {
		return fail(fmt.Errorf("private UDS socket identity changed during setup"))
	}
	return owned, nil
}

type ownedListener struct {
	net.Listener
	path         string
	name         string
	dev, ino     uint64
	identityFile *os.File
	parentFile   *os.File
	closeOnce    sync.Once
	closeErr     error
}

func (listener *ownedListener) Addr() net.Addr {
	return &net.UnixAddr{Name: listener.path, Net: "unix"}
}

func (listener *ownedListener) Close() error {
	listener.closeOnce.Do(func() {
		listener.closeErr = listener.closeOwnedPath()
	})
	return listener.closeErr
}

func (listener *ownedListener) closeOwnedPath() (err error) {
	if listener.parentFile != nil {
		defer func() { err = errors.Join(err, listener.parentFile.Close()) }()
	}
	if listener.identityFile != nil {
		defer func() { err = errors.Join(err, listener.identityFile.Close()) }()
	}
	// The canonical, effective-UID-owned 0700 parent is the trust boundary
	// against untrusted pathname writers. Fstatat never follows a replacement
	// symlink, and the pinned directory keeps ancestor redirection from changing
	// which directory is inspected or cleaned.
	owned := listener.ownsPath()
	err = listener.Listener.Close()
	if owned {
		err = errors.Join(err, listener.removeOwnPath())
	}
	return err
}

func (listener *ownedListener) removeOwnPath() error {
	if !listener.ownsPath() {
		return nil
	}
	err := unix.Unlinkat(int(listener.parentFile.Fd()), listener.name, 0)
	if os.IsNotExist(err) {
		return nil
	}
	return err
}

func (listener *ownedListener) ownsPath() bool {
	var identity unix.Stat_t
	if err := unix.Fstatat(int(listener.parentFile.Fd()), listener.name, &identity, unix.AT_SYMLINK_NOFOLLOW); err != nil {
		return false
	}
	return identity.Dev == listener.dev && identity.Ino == listener.ino
}

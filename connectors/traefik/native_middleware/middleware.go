// SPDX-License-Identifier: Apache-2.0

// Package native_middleware provides a repository-owned Traefik middleware
// entry point with a deliberately narrow, streaming engine seam.
//
// The public CreateConfig and New functions use Traefik's Go middleware
// shape: Traefik supplies an http.Handler and calls ServeHTTP for each
// request.  The package imports no Traefik internals, Common runtime code, or
// libmodsecurity. That keeps the source buildable as a local plugin package;
// the selected host probe reaches Common/libmodsecurity through a private
// persistent Unix-domain socket service instead. Source compilation alone is
// still not rule-evaluation or runtime evidence.
//
// Traefik's local-plugin loader resolves the exported constructor through the
// final module-path component. Keep this package name aligned with the
// “native_middleware“ directory/module suffix so the pinned host can load
// the plugin instead of treating it as an unregistered alternate source.
package native_middleware

import (
	"bufio"
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unicode"
	"unicode/utf8"
)

const (
	defaultMaxHeaderCount         = 128
	defaultMaxHeaderBytes         = 64 << 10
	defaultMaxRequestChunkBytes   = 32 << 10
	defaultMaxResponseChunkBytes  = 32 << 10
	defaultRequestBodyIdleTimeout = 1 * time.Second
	maximumRequestBodyIdleTimeout = 60 * time.Second
	defaultMaxHeldRequests        = 128
	maximumHeldRequests           = 4096
)

var (
	// ErrRequestRejected is returned to the downstream handler's request-body
	// reader after a prospective engine decision rejects a request-body chunk.
	// The middleware writes the decision only if response headers have not
	// already committed.
	ErrRequestRejected = errors.New("modsecurity native middleware: request rejected")

	// ErrResponseRejected is returned from Write/ReadFrom when a prospective
	// decision is made. In Strict mode the committed-response error reaches
	// the native handler abort path; transport observation establishes its effect.
	ErrResponseRejected = errors.New("modsecurity native middleware: response rejected")
)

// Config is intentionally limited to bounded streaming controls. It is the
// config object Traefik supplies to CreateConfig/New when this package is used
// as a Go middleware plugin.
//
// EngineMode selects the persistent local UDS engine service. The only
// accepted value is "uds" so an operator-provided configuration cannot turn a
// loaded security middleware into an always-allow side path.
type Config struct {
	// RequestHoldDirectory opts into disk-backed pre-upstream Phase 2 gating.
	// Use a private, quota-managed directory owned by the Traefik process.
	RequestHoldDirectory string `json:"requestHoldDirectory,omitempty"`
	// MaxHeldRequests bounds the request bodies held on disk at the same time.
	MaxHeldRequests      int `json:"maxHeldRequests,omitempty"`
	MaxHeaderCount       int `json:"maxHeaderCount,omitempty"`
	MaxHeaderBytes       int `json:"maxHeaderBytes,omitempty"`
	MaxRequestChunkBytes int `json:"maxRequestChunkBytes,omitempty"`
	// Decoder tombstone: every supplied legacy value is rejected; never a limit.
	MaxResponseBodyBytes         *int64 `json:"maxResponseBodyBytes,omitempty"`
	MaxRequestBodyBytes          *int64 `json:"maxRequestBodyBytes,omitempty"`
	RequestBodyIdleTimeoutMillis int    `json:"requestBodyIdleTimeoutMillis,omitempty"`
	MaxResponseChunkBytes        int    `json:"maxResponseChunkBytes,omitempty"`
	TransactionIDHeader          string `json:"transactionIDHeader,omitempty"`
	EngineMode                   string `json:"engineMode,omitempty"`
	// Phase4Mode defaults to off, preserving native intervention behavior.
	// Safe enforces before commitment; Strict also aborts a committed stream.
	Phase4Mode       string `json:"phase4Mode,omitempty"`
	EngineSocketPath string `json:"engineSocketPath,omitempty"`
}

// UnmarshalJSON rejects removed keys even when their value is null. The
// exported tombstone also covers the host's direct struct decoder.
func (config *Config) UnmarshalJSON(data []byte) error {
	var keys map[string]json.RawMessage
	if err := json.Unmarshal(data, &keys); err != nil {
		return err
	}
	for key := range keys {
		if strings.EqualFold(key, "maxResponseBodyBytes") {
			return errors.New("modsecurity native middleware: maxResponseBodyBytes was removed; configure SecResponseBodyLimit and SecResponseBodyLimitAction")
		}
		if strings.EqualFold(key, "maxRequestBodyBytes") {
			return errors.New("modsecurity native middleware: maxRequestBodyBytes was removed; configure SecRequestBodyLimit and SecRequestBodyLimitAction")
		}
	}
	type plainConfig Config
	var decoded plainConfig
	// The embedded Yaegi interpreter requires the explicit interface conversion
	// when passing this local config type to the binary JSON decoder.
	if err := json.Unmarshal(data, any(&decoded)); err != nil {
		return err
	}
	*config = Config(decoded)
	return nil
}

// CreateConfig returns safe bounded defaults. It is the standard Traefik Go
// plugin configuration entry point.
func CreateConfig() *Config {
	return &Config{
		MaxHeldRequests:              defaultMaxHeldRequests,
		MaxHeaderCount:               defaultMaxHeaderCount,
		MaxHeaderBytes:               defaultMaxHeaderBytes,
		MaxRequestChunkBytes:         defaultMaxRequestChunkBytes,
		RequestBodyIdleTimeoutMillis: int(defaultRequestBodyIdleTimeout / time.Millisecond),
		MaxResponseChunkBytes:        defaultMaxResponseChunkBytes,
		TransactionIDHeader:          "X-Request-Id",
		EngineMode:                   "uds",
		Phase4Mode:                   "off",
	}
}

func normalizedConfig(config *Config) (Config, error) {
	if config == nil {
		return Config{}, errors.New("modsecurity native middleware: config is required")
	}
	value := *config
	applyConfigDefaults(&value)
	if err := validateConfigLimits(value); err != nil {
		return Config{}, err
	}
	if err := validateEngineConfig(value); err != nil {
		return Config{}, err
	}
	return value, nil
}

func applyConfigDefaults(value *Config) {
	if value == nil {
		return
	}
	if value.MaxHeldRequests == 0 {
		value.MaxHeldRequests = defaultMaxHeldRequests
	}
	if value.MaxHeaderCount == 0 {
		value.MaxHeaderCount = defaultMaxHeaderCount
	}
	if value.MaxHeaderBytes == 0 {
		value.MaxHeaderBytes = defaultMaxHeaderBytes
	}
	if value.MaxRequestChunkBytes == 0 {
		value.MaxRequestChunkBytes = defaultMaxRequestChunkBytes
	}

	if value.RequestBodyIdleTimeoutMillis == 0 {
		value.RequestBodyIdleTimeoutMillis = int(defaultRequestBodyIdleTimeout / time.Millisecond)
	}
	if value.MaxResponseChunkBytes == 0 {
		value.MaxResponseChunkBytes = defaultMaxResponseChunkBytes
	}
	if value.TransactionIDHeader == "" {
		value.TransactionIDHeader = "X-Request-Id"
	}
	if value.Phase4Mode == "" {
		value.Phase4Mode = "off"
	}
	if value.EngineMode == "" {
		value.EngineMode = "uds"
	}

}

func validateConfigLimits(value Config) error {
	if value.RequestHoldDirectory != "" && !filepath.IsAbs(value.RequestHoldDirectory) {
		return errors.New("modsecurity native middleware: requestHoldDirectory must be absolute")
	}
	if value.MaxHeldRequests < 1 || value.MaxHeldRequests > maximumHeldRequests {
		return fmt.Errorf("modsecurity native middleware: maxHeldRequests must be between 1 and %d", maximumHeldRequests)
	}
	if value.MaxHeaderCount <= 0 || value.MaxHeaderBytes <= 0 ||
		value.MaxRequestChunkBytes <= 0 ||
		value.MaxResponseChunkBytes <= 0 {
		return errors.New("modsecurity native middleware: all limits must be positive")
	}
	if value.MaxResponseBodyBytes != nil {
		return errors.New("modsecurity native middleware: maxResponseBodyBytes was removed; configure SecResponseBodyLimit and SecResponseBodyLimitAction")
	}
	if value.MaxRequestBodyBytes != nil {
		return errors.New("modsecurity native middleware: maxRequestBodyBytes was removed; configure SecRequestBodyLimit and SecRequestBodyLimitAction")
	}
	if value.RequestBodyIdleTimeoutMillis <= 0 || value.RequestBodyIdleTimeoutMillis > int(maximumRequestBodyIdleTimeout/time.Millisecond) {
		return fmt.Errorf("modsecurity native middleware: requestBodyIdleTimeoutMillis must be between 1 and %d", int(maximumRequestBodyIdleTimeout/time.Millisecond))
	}

	if strings.TrimSpace(value.TransactionIDHeader) == "" {
		return errors.New("modsecurity native middleware: transactionIDHeader is required")
	}
	return nil
}

func validateEngineConfig(value Config) error {
	if value.Phase4Mode != "off" && value.Phase4Mode != "safe" && value.Phase4Mode != "strict" {
		return fmt.Errorf("modsecurity native middleware: unsupported phase4Mode %q", value.Phase4Mode)
	}
	if value.EngineMode != "uds" {
		return fmt.Errorf("modsecurity native middleware: unsupported engineMode %q", value.EngineMode)
	}
	if !safeUnixSocketPath(value.EngineSocketPath) {
		return errors.New("modsecurity native middleware: engineSocketPath must be an absolute private path without parent segments")
	}
	if value.MaxHeaderCount > udsMaxHeaders ||
		value.MaxHeaderBytes > udsMaxPayload ||
		value.MaxRequestChunkBytes > udsMaxChunk ||
		value.MaxResponseChunkBytes > udsMaxChunk {
		return errors.New("modsecurity native middleware: uds limits exceed the local engine wire contract")
	}
	return nil
}

func safeUnixSocketPath(path string) bool {
	if !strings.HasPrefix(path, "/") || strings.ContainsRune(path, '\x00') {
		return false
	}
	for _, component := range strings.Split(path, "/") {
		if component == ".." {
			return false
		}
	}
	return true
}

// Direction keeps the engine seam independent of Traefik and HTTP plumbing.
type Direction string

const (
	DirectionRequest  Direction = "request"
	DirectionResponse Direction = "response"
)

// Header is a bounded borrowed view passed to a TransactionOpener callback. Implementers
// must consume it synchronously and must not retain header values.
type Header struct {
	Name  string
	Value string
}

// Metadata intentionally contains only routing/request identifiers, never a
// request or response body payload.
type Metadata struct {
	TransactionID string
	Method        string
	RequestURI    string
	HTTPVersion   string
	Hostname      string
	ClientAddress string
	ClientPort    int
	ServerAddress string
	ServerPort    int
}

// Action is a prospective engine result. Only a decision discovered before
// response commitment can change the HTTP response. A late disruptive result
// is log-only in Off/Safe; Strict separately confirms an executed host abort.
type Action string

const (
	ActionAllow    Action = "allow"
	ActionDeny     Action = "deny"
	ActionRedirect Action = "redirect"
)

// Decision is supplied by the future engine bridge. Status and Location are
// normalized before being written to a client response.
type Decision struct {
	Action   Action
	Status   int
	Location string
}

func allowDecision() Decision {
	return Decision{Action: ActionAllow}
}

func (decision Decision) disruptive() bool {
	return decision.Action == ActionDeny || decision.Action == ActionRedirect
}

// Summary is the metadata-only lifecycle record passed to Transaction.Close.
// It deliberately keeps counters and outcomes, never body content.
type Summary struct {
	TransactionID       string
	RequestHeaderCount  uint64
	ResponseHeaderCount uint64
	RequestBodyChunks   uint64
	ResponseBodyChunks  uint64
	RequestBodyBytes    int64
	ResponseBodyBytes   int64
	RequestEOS          bool
	ResponseEOS         bool
	ResponseIncomplete  bool
	ResponseCommitted   bool
	LateAction          string
}

// TransactionOpener is the package-local test seam around the UDS bridge. An
// opener receives bounded, incremental callbacks only and must never retain
// borrowed body slices.
type TransactionOpener interface {
	Open(context.Context, Metadata) (Transaction, error)
}

// Engine remains a source-compatible name for existing plugin consumers.
type Engine = TransactionOpener

// Transaction consumes the request/response lifecycle for one HTTP request.
// Body slices are borrowed and valid only for the duration of the callback.
type Transaction interface {
	ProcessHeaders(context.Context, Direction, []Header, bool) (Decision, error)
	ProcessBody(context.Context, Direction, []byte, bool) (Decision, error)
	Close(context.Context, Summary)
}

// responseHeaderProcessor carries the real host response status/version to
// engines that need Common Phase 3 input. Older test engines continue through
// Transaction.ProcessHeaders without an adapter-visible status.
type responseHeaderProcessor interface {
	ProcessResponseHeaders(context.Context, int, string, []Header) (Decision, error)
}

// responseCommitter receives host commit metadata immediately after
// the underlying ResponseWriter has accepted headers or body bytes.
type responseCommitter interface {
	SetResponseCommit(context.Context, bool, bool) error
}

// outcomeAcknowledger is deliberately a coordination seam only. It is called
// after a concrete host decision is written, or when a committed Phase-4
// decision is downgraded to log-only. It is not an evidence claim by itself.
// strictAbortAcknowledger receives confirmation only after this adapter has
// successfully closed its own late-Strict HTTP/1 connection.
type strictAbortAcknowledger interface {
	AcknowledgeStrictAbort(context.Context, int) error
}

type outcomeAcknowledger interface {
	AcknowledgeApplied(context.Context, Decision) error
	AcknowledgeLateLogOnly(context.Context, int) error
}

// Middleware is an http.Handler suitable for Traefik's Go middleware API.
// New always creates the configured UDS bridge. Package tests use
// newWithEngine to supply a recording engine.
type Middleware struct {
	// heldRequests counts the requests that currently use the hold directory.
	heldRequests atomic.Int32
	next         http.Handler
	config       Config
	engine       TransactionOpener
	name         string
}

// New is Traefik's Go plugin entry point. Its http.Handler return signature is
// intentionally the one expected by Traefik's Yaegi middleware contract. The
// full-lifecycle host probe selects this local plugin independently from the
// existing forwardAuth compatibility connector. `uds` selects a separately
// started persistent local engine-service; that selection alone is not a
// promoted capability or host-outcome claim.
func New(_ context.Context, next http.Handler, config *Config, name string) (http.Handler, error) {
	normalized, err := normalizedConfig(config)
	if err != nil {
		return nil, err
	}
	middleware, err := newMiddleware(next, normalized, name,
		newUnixSocketEngine(normalized.EngineSocketPath))
	if err != nil {
		return nil, err
	}
	if err := writeConstructorReceipt(
		os.Getenv("MSCONNECTOR_NATIVE_CONSTRUCTOR_RECEIPT_PATH"),
		os.Getenv("MSCONNECTOR_NATIVE_CONSTRUCTOR_RUN_ID"),
		os.Getenv("MSCONNECTOR_NATIVE_CONSTRUCTOR_SELECTION_SHA256"),
		middleware.config, name, os.Getpid()); err != nil {
		return nil, err
	}
	return middleware, nil
}

const constructorReceiptSchema = "msconnector-native-constructor-v1"

// constructorReceipt attests only values received by this successful plugin
// constructor. Provider routing, protocol and Engine rule loading require
// independent observations and are deliberately not attested here.
type constructorReceipt struct {
	SchemaVersion                 int    `json:"schema_version"`
	Kind                          string `json:"kind"`
	RunID                         string `json:"run_id"`
	ProcessID                     int    `json:"process_id"`
	SelectionSHA256               string `json:"selection_sha256"`
	ConfigSHA256                  string `json:"config_sha256"`
	MiddlewareNameSHA256          string `json:"middleware_name_sha256"`
	TransactionIDHeaderSHA256     string `json:"transaction_id_header_sha256"`
	EngineSocketPathSHA256        string `json:"engine_socket_path_sha256"`
	MaxHeaderCount                int    `json:"max_header_count"`
	MaxHeaderBytes                int    `json:"max_header_bytes"`
	MaxRequestChunkBytes          int    `json:"max_request_chunk_bytes"`
	MaxResponseChunkBytes         int    `json:"max_response_chunk_bytes"`
	RequestBodyIdleTimeoutMillis  int    `json:"request_body_idle_timeout_millis"`
	EngineMode                    string `json:"engine_mode"`
	Phase4Mode                    string `json:"phase4_mode"`
	PluginValuesAttested          bool   `json:"plugin_values_attested"`
	ProviderConfigurationAttested bool   `json:"provider_configuration_attested"`
	HostProtocolAttested          bool   `json:"host_protocol_attested"`
	EngineRulesLoadedAttested     bool   `json:"engine_rules_loaded_attested"`
}

func validConstructorRunID(value string) bool {
	if len(value) == 0 || len(value) > 96 {
		return false
	}
	for _, character := range value {
		if (character < 'a' || character > 'z') &&
			(character < 'A' || character > 'Z') &&
			(character < '0' || character > '9') &&
			character != '-' && character != '_' {
			return false
		}
	}
	return true
}

func constructorSHA256(value []byte) string {
	return fmt.Sprintf("%x", sha256.Sum256(value))
}

// writeConstructorReceipt is enabled only by a complete, matching launch
// selection. The selection digest is SHA256(schema + NUL + runID + NUL +
// middlewareName + NUL + json.Marshal(the normalized Config)). Text-valued
// configuration fields are represented only by digests in the output.
func writeConstructorReceipt(receiptPath, runID, expectedSelection string, config Config, name string, processID int) error {
	if receiptPath == "" && runID == "" && expectedSelection == "" {
		return nil
	}
	if !validConstructorRunID(runID) || len(expectedSelection) != 64 ||
		len(name) > 256 || strings.ContainsRune(name, '\x00') ||
		len(config.TransactionIDHeader) > 256 || len(config.EngineSocketPath) > 4096 ||
		processID <= 0 || config.Phase4Mode != "safe" {
		return errors.New("modsecurity native middleware: invalid constructor receipt selection")
	}
	configBytes, err := json.Marshal(config)
	if err != nil {
		return errors.New("modsecurity native middleware: constructor receipt encoding failed")
	}
	selection := constructorReceiptSchema + "\x00" + runID + "\x00" + name + "\x00" + string(configBytes)
	selectionDigest := constructorSHA256([]byte(selection))
	if expectedSelection != selectionDigest {
		return errors.New("modsecurity native middleware: constructor receipt selection mismatch")
	}
	receipt := constructorReceipt{
		SchemaVersion: 1, Kind: constructorReceiptSchema, RunID: runID, ProcessID: processID,
		SelectionSHA256: selectionDigest, ConfigSHA256: constructorSHA256(configBytes),
		MiddlewareNameSHA256:      constructorSHA256([]byte(name)),
		TransactionIDHeaderSHA256: constructorSHA256([]byte(config.TransactionIDHeader)),
		EngineSocketPathSHA256:    constructorSHA256([]byte(config.EngineSocketPath)),
		MaxHeaderCount:            config.MaxHeaderCount, MaxHeaderBytes: config.MaxHeaderBytes,
		MaxRequestChunkBytes:         config.MaxRequestChunkBytes,
		MaxResponseChunkBytes:        config.MaxResponseChunkBytes,
		RequestBodyIdleTimeoutMillis: config.RequestBodyIdleTimeoutMillis,
		EngineMode:                   config.EngineMode, Phase4Mode: config.Phase4Mode, PluginValuesAttested: true,
	}
	encoded, err := json.Marshal(receipt)
	if err != nil || len(encoded) > 2048 {
		return errors.New("modsecurity native middleware: constructor receipt encoding failed")
	}
	return createConstructorReceipt(receiptPath, append(encoded, '\n'))
}

// The launcher verifies ownership and keeps this parent private throughout
// the run. The ancestry check rejects observed symlinks; it is not an atomic
// defense against another process with the same UID replacing an ancestor.
func validateConstructorReceiptPath(path string) error {
	if len(path) == 0 || len(path) > 4096 || !filepath.IsAbs(path) ||
		filepath.Clean(path) != path || strings.ContainsRune(path, '\x00') {
		return errors.New("modsecurity native middleware: invalid constructor receipt path")
	}
	parent := filepath.Dir(path)
	for current := parent; ; current = filepath.Dir(current) {
		observed, err := os.Lstat(current)
		if err != nil || !observed.IsDir() {
			return errors.New("modsecurity native middleware: invalid constructor receipt parent")
		}
		if current == parent && observed.Mode().Perm() != 0700 {
			return errors.New("modsecurity native middleware: constructor receipt parent is not private")
		}
		if current == filepath.Dir(current) {
			break
		}
	}
	return nil
}

type constructorReceiptFile interface {
	Write([]byte) (int, error)
	Sync() error
	Close() error
}

func commitConstructorReceipt(file constructorReceiptFile, encoded []byte) error {
	written, writeErr := file.Write(encoded)
	var syncErr error
	if writeErr == nil && written == len(encoded) {
		syncErr = file.Sync()
	}
	closeErr := file.Close()
	if writeErr != nil || written != len(encoded) || syncErr != nil || closeErr != nil {
		return errors.New("modsecurity native middleware: constructor receipt write failed")
	}
	return nil
}

func createConstructorReceipt(path string, encoded []byte) error {
	if err := validateConstructorReceiptPath(path); err != nil {
		return err
	}
	file, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		return errors.New("modsecurity native middleware: constructor receipt create failed")
	}
	return commitConstructorReceipt(file, encoded)
}

// newWithEngine is a package-private test seam. It is deliberately not a
// Traefik constructor so deployed configurations cannot substitute the UDS
// Common/libmodsecurity engine with an always-allow implementation.
func newWithEngine(next http.Handler, config *Config, name string, engine TransactionOpener) (*Middleware, error) {
	normalized, err := normalizedConfig(config)
	if err != nil {
		return nil, err
	}
	return newMiddleware(next, normalized, name, engine)
}

func newMiddleware(next http.Handler, config Config, name string, engine TransactionOpener) (*Middleware, error) {
	if next == nil {
		return nil, errors.New("modsecurity native middleware: next handler is required")
	}
	if engine == nil {
		return nil, errors.New("modsecurity native middleware: engine is required")
	}
	return &Middleware{next: next, config: config, engine: engine, name: name}, nil
}

// ServeHTTP evaluates bounded chunks. Opt-in request holding spools inspected
// bytes to private disk before forwarding; responses remain incremental.
func (middleware *Middleware) ServeHTTP(writer http.ResponseWriter, request *http.Request) {
	if middleware.holdsRequests() && (request.Method == http.MethodConnect || request.Header.Get("Upgrade") != "") {
		http.Error(writer, "modsecurity request hold does not support protocol upgrades", http.StatusNotImplemented)
		return
	}
	requestContext := request.Context()
	requestHeaders, err := boundedRequestHeaders(request.Header, request.Host, middleware.config)
	if err != nil {
		http.Error(writer, "request headers exceed middleware limits", http.StatusRequestHeaderFieldsTooLarge)
		return
	}
	metadata := Metadata{
		TransactionID: request.Header.Get(middleware.config.TransactionIDHeader),
		Method:        request.Method,
		RequestURI:    request.URL.RequestURI(),
		HTTPVersion:   request.Proto,
		Hostname:      request.Host,
	}
	metadata.ClientAddress, metadata.ClientPort = endpointFromAddress(request.RemoteAddr, 0)
	defaultServerPort := 80
	if request.TLS != nil {
		defaultServerPort = 443
	}
	metadata.ServerAddress, metadata.ServerPort = endpointFromAddress(request.Host, defaultServerPort)
	if metadata.ServerAddress == "" {
		metadata.ServerAddress = request.Host
	}
	transaction, err := middleware.engine.Open(requestContext, metadata)
	if err != nil {
		http.Error(writer, "modsecurity middleware engine unavailable", http.StatusInternalServerError)
		return
	}

	state := &streamState{
		config:   middleware.config,
		metadata: metadata,
		engine:   transaction,
	}
	defer state.close(requestContext)

	// A zero Content-Length is not by itself proof that Body cannot yield
	// bytes: test adapters and nonstandard middleware can still provide a
	// readable body. Only nil or the canonical NoBody sentinel can skip the
	// bounded P2 reader without leaving a body-bearing bypass.
	requestEnd := request.Body == nil || request.Body == http.NoBody
	decision, err := state.processHeaders(requestContext, DirectionRequest, requestHeaders, requestEnd)
	if err != nil {
		http.Error(writer, "modsecurity middleware request-header evaluation failed", http.StatusInternalServerError)
		return
	}
	if decision.disruptive() {
		state.writeDecision(requestContext, writer, decision)
		return
	}
	if requestEnd {
		state.markRequestEOS()
	}

	middleware.serveApplication(writer, request, state, requestEnd)
}

func (middleware *Middleware) serveApplication(writer http.ResponseWriter, request *http.Request, state *streamState, requestEnd bool) {
	response := newResponseWriter(request, writer, state)
	defer response.confirmStrictH1Abort()
	originalBody := request.Body
	if originalBody != nil {
		inspectingBody := &inspectingRequestBody{request: request, source: originalBody, state: state}
		state.requestBody = inspectingBody
		if middleware.holdsRequests() && !requestEnd {
			held, cleanup := middleware.prepareHeldRequest(writer, request, inspectingBody)
			if held == nil {
				return
			}
			defer cleanup()
			request = held
		} else {
			request.Body = inspectingBody
			defer func() { request.Body = originalBody }()
		}
	}
	middleware.serveNext(response, request)
	response.finish()
}

func (middleware *Middleware) holdsRequests() bool {
	return middleware.config.RequestHoldDirectory != ""
}

// acquireHoldSlot admits at most maxHeldRequests requests. A counter
// replaces a buffered channel because Yaegi, which runs this plugin in Traefik,
// blocks when a deferred call runs a stored function that receives from a
// channel.
func (middleware *Middleware) acquireHoldSlot() bool {
	for {
		held := middleware.heldRequests.Load()
		if held >= int32(middleware.config.MaxHeldRequests) {
			return false
		}
		if middleware.heldRequests.CompareAndSwap(held, held+1) {
			return true
		}
	}
}

func (middleware *Middleware) releaseHoldSlot() {
	middleware.heldRequests.Add(-1)
}

func (middleware *Middleware) prepareHeldRequest(writer http.ResponseWriter, request *http.Request, source *inspectingRequestBody) (*http.Request, func()) {
	if !middleware.acquireHoldSlot() {
		// Without request EOS the engine refuses FINISH, and that failure would
		// abort the connection before the client receives this status.
		source.state.markResponseIncomplete()
		http.Error(writer, "modsecurity request hold capacity exhausted", http.StatusServiceUnavailable)
		return nil, nil
	}
	transferred := false
	defer func() {
		if !transferred {
			middleware.releaseHoldSlot()
		}
	}()
	held, cleanup, err := holdInspectedRequest(middleware.config.RequestHoldDirectory, source)
	if err != nil {
		decision, _ := source.state.pendingRequestResult()
		if decision.disruptive() {
			source.state.writeDecision(request.Context(), writer, decision)
		} else {
			source.state.markResponseIncomplete()
			http.Error(writer, "modsecurity request hold failed", http.StatusInternalServerError)
		}
		return nil, nil
	}
	clone := request.Clone(request.Context())
	clone.Body = held
	clone.GetBody = nil
	transferred = true
	return clone, func() {
		defer middleware.releaseHoldSlot()
		cleanup()
	}
}

// holdInspectedRequest copies only bytes accepted by the inspecting reader.
// A Phase 2 denial, cancellation or storage error never reaches next.
func holdInspectedRequest(directory string, source *inspectingRequestBody) (*os.File, func(), error) {
	defer source.Close()
	info, err := os.Stat(directory)
	if err != nil {
		return nil, nil, err
	}
	if !info.IsDir() || info.Mode().Perm()&0077 != 0 {
		return nil, nil, errors.New("modsecurity request hold directory must be private")
	}
	file, err := os.CreateTemp(directory, "modsecurity-request-*")
	if err != nil {
		return nil, nil, err
	}
	cleanup := func() {
		_ = file.Close()
		_ = os.Remove(file.Name())
	}
	if _, err := io.Copy(file, source); err != nil {
		cleanup()
		return nil, nil, err
	}
	if err := source.request.Context().Err(); err != nil {
		cleanup()
		return nil, nil, err
	}
	if _, err := file.Seek(0, io.SeekStart); err != nil {
		cleanup()
		return nil, nil, err
	}
	return file, cleanup, nil
}

// serveNext contains only a downstream abort after our complete pre-commit
// denial. Reverse proxies may abort after their body reader receives the
// terminal rejection, even though our writer already delivered the denial.
// Every incomplete stream, unrelated panic and late Strict abort still escapes.
func (middleware *Middleware) serveNext(response *responseWriter, request *http.Request) {
	defer func() {
		if value := recover(); value != nil {
			if value == http.ErrAbortHandler && response.rejected && !response.responseIncomplete && !response.state.responseIsIncomplete() {
				return
			}
			panic(value)
		}
	}()
	middleware.next.ServeHTTP(response, request)
}

func endpointFromAddress(value string, fallbackPort int) (string, int) {
	if value == "" {
		return "", fallbackPort
	}
	host, portText, err := net.SplitHostPort(value)
	if err == nil {
		port := fallbackPort
		if parsed, parseErr := strconv.Atoi(portText); parseErr == nil && parsed >= 0 && parsed <= 65535 {
			port = parsed
		}
		return host, port
	}
	return strings.Trim(value, "[]"), fallbackPort
}

type streamState struct {
	mu       sync.Mutex
	config   Config
	metadata Metadata
	engine   Transaction

	requestHeaderCount  uint64
	responseHeaderCount uint64
	requestBodyChunks   uint64
	responseBodyChunks  uint64
	requestBodyBytes    int64
	responseBodyBytes   int64
	requestBody         *inspectingRequestBody
	requestEOS          bool
	responseEOS         bool
	responseIncomplete  bool
	responseCommitted   bool
	responseStatus      int
	lateAction          string

	pendingRequestDecision Decision
	pendingRequestError    error
	closed                 bool
	terminalError          error
}

func (state *streamState) processHeaders(contextValue context.Context, direction Direction, headers []Header, end bool) (Decision, error) {
	state.mu.Lock()
	defer state.mu.Unlock()
	if direction == DirectionRequest {
		state.requestHeaderCount += uint64(len(headers))
	} else {
		state.responseHeaderCount += uint64(len(headers))
	}
	if state.terminalError != nil {
		return allowDecision(), state.terminalError
	}
	decision, err := state.engine.ProcessHeaders(contextValue, direction, headers, end)
	if err != nil {
		state.terminalError = err
	}
	return decision, err
}

func (state *streamState) processResponseHeaders(contextValue context.Context, status int, headers []Header) (Decision, error) {
	state.mu.Lock()
	defer state.mu.Unlock()
	if state.terminalError != nil {
		return allowDecision(), state.terminalError
	}
	state.responseHeaderCount += uint64(len(headers))
	if processor, ok := state.engine.(responseHeaderProcessor); ok {
		decision, err := processor.ProcessResponseHeaders(contextValue, status, state.metadata.HTTPVersion, headers)
		if err != nil {
			state.terminalError = err
		}
		return decision, err
	}
	decision, err := state.engine.ProcessHeaders(contextValue, DirectionResponse, headers, false)
	if err != nil {
		state.terminalError = err
	}
	return decision, err
}

// processRequestBody returns an error only for a request-side rejection or an
// engine failure. The pending result is also retained so a handler that tries
// to write after Read returns can still be blocked before commitment.
func (state *streamState) processRequestBody(contextValue context.Context, chunk []byte, end bool) error {
	state.mu.Lock()
	defer state.mu.Unlock()
	if state.terminalError != nil {
		return state.terminalError
	}
	if end && state.requestEOS {
		return nil
	}
	if state.requestBodyBytes < 0 || int64(len(chunk)) > math.MaxInt64-state.requestBodyBytes || state.requestBodyChunks == math.MaxUint64 {
		return errors.New("request accounting overflow")
	}
	state.requestBodyChunks++
	state.requestBodyBytes += int64(len(chunk))
	decision, err := state.engine.ProcessBody(contextValue, DirectionRequest, chunk, end)
	if end && err == nil {
		state.requestEOS = true
	}
	if err != nil {
		state.pendingRequestError = err
		state.terminalError = err
		return err
	}
	if decision.disruptive() {
		state.pendingRequestDecision = decision
		return ErrRequestRejected
	}
	return nil
}

// processResponseBody invokes the engine before a bounded slice is forwarded.
// Off preserves native pre-commit enforcement and late log-only behavior.
// Safe also leaves a late rule intervention log-only; Strict requests an abort.
// Only the host transport observer can establish an actual abort.
func (state *streamState) processResponseBody(contextValue context.Context, chunk []byte, end, beforeCommit bool) (Decision, error) {
	state.mu.Lock()
	defer state.mu.Unlock()
	if state.terminalError != nil {
		return allowDecision(), state.terminalError
	}
	if end && state.responseEOS {
		return allowDecision(), nil
	}
	if state.responseBodyBytes < 0 {
		return Decision{}, errors.New("response accounting overflow")
	}
	state.observeResponseBodyLocked(len(chunk))
	decision, err := state.engine.ProcessBody(contextValue, DirectionResponse, chunk, end)
	if err != nil {
		state.terminalError = err
		return allowDecision(), err
	}
	if decision.disruptive() && !beforeCommit {
		if state.config.Phase4Mode == "strict" {
			// This requests the existing net/http abort path. The transport
			// observer must independently prove a reset; no host outcome is
			// acknowledged before the host has executed that path.
			state.lateAction = "strict_abort_requested"
			state.markResponseIncompleteLocked()
			state.terminalError = ErrResponseRejected
			return allowDecision(), ErrResponseRejected
		}
		if reporter, ok := state.engine.(outcomeAcknowledger); ok {
			if err := reporter.AcknowledgeLateLogOnly(contextValue, state.responseStatus); err != nil {
				state.markResponseIncompleteLocked()
				state.terminalError = err
				return allowDecision(), err
			}
		}
		state.lateAction = "log_only"
		if end {
			state.responseEOS = true
		}
		return allowDecision(), nil
	}
	if end {
		state.responseEOS = true
	}
	return decision, nil
}

// observeResponseBodyLocked updates response counters while state.mu is held.
func (state *streamState) observeResponseBodyLocked(length int) {
	// Response observations must not impose a cumulative delivery limit.
	if state.responseBodyChunks < math.MaxUint64 {
		state.responseBodyChunks++
	}
	if int64(length) > math.MaxInt64-state.responseBodyBytes {
		state.responseBodyBytes = math.MaxInt64
	} else {
		state.responseBodyBytes += int64(length)
	}
}

func (state *streamState) responseFailure() error {
	state.mu.Lock()
	defer state.mu.Unlock()
	return state.terminalError
}

func (state *streamState) recordResponseError(err error) {
	if err == nil {
		return
	}
	state.mu.Lock()
	if state.terminalError == nil {
		state.terminalError = err
	}
	state.mu.Unlock()
}

func (state *streamState) pendingRequestResult() (Decision, error) {
	state.mu.Lock()
	defer state.mu.Unlock()
	return state.pendingRequestDecision, state.pendingRequestError
}

// ensureRequestEOS drains a body that the downstream handler did not consume.
// It is called immediately before response-header evaluation, so P3 and host
// response commitment cannot run ahead of the request-body phase. The drain
// uses the same bounded inspecting reader as normal handler reads and fails
// closed on source errors, cancellation, or an idle source. The timeout
// callback closes the owned source; no drain goroutine is created. Sources
// must honor io.ReadCloser's contract that Close unblocks Read. A source that
// violates that contract remains a host integration risk and cannot produce
// EOS evidence.
func (state *streamState) ensureRequestEOS() error {
	state.mu.Lock()
	if state.requestEOS {
		state.mu.Unlock()
		return nil
	}
	body := state.requestBody
	state.mu.Unlock()
	if err := state.pendingRequestBlocker(); err != nil {
		return err
	}
	if body == nil {
		state.markRequestEOS()
		return nil
	}

	buffer := make([]byte, state.config.MaxRequestChunkBytes)
	for {
		// Read is the single inspection path: it applies the per-read idle
		// deadline and also records body chunks, limits, decisions, and EOS.
		count, readErr := body.Read(buffer)
		if readErr != nil && !errors.Is(readErr, io.EOF) {
			state.recordRequestError(readErr)
			return readErr
		}
		if errors.Is(readErr, io.EOF) {
			return nil
		}
		if count == 0 {
			err := errors.New("modsecurity native middleware: request body made no progress")
			state.recordRequestError(err)
			return err
		}
	}
}

// pendingRequestBlocker stops all further source reads after a disruptive P2
// result or request inspection error. A native disruptive result remains
// terminal even when the handler subsequently tries to send a response.
func (state *streamState) pendingRequestBlocker() error {
	state.mu.Lock()
	defer state.mu.Unlock()
	if state.pendingRequestDecision.disruptive() {
		return ErrRequestRejected
	}
	return state.pendingRequestError
}

func (state *streamState) recordRequestError(err error) {
	state.mu.Lock()
	if state.pendingRequestError == nil {
		state.pendingRequestError = err
	}
	if state.terminalError == nil {
		state.terminalError = err
	}
	state.mu.Unlock()
}

func (state *streamState) markResponseCommit(contextValue context.Context, status int, headersSent, bodyStarted bool) error {
	state.mu.Lock()
	if headersSent || bodyStarted {
		state.responseCommitted = true
	}
	if status >= 100 && status <= 999 {
		state.responseStatus = status
	}
	failed := state.terminalError
	state.mu.Unlock()
	if failed != nil {
		return failed
	}
	state.reportResponseCommit(contextValue, headersSent, bodyStarted)
	return nil
}

func (state *streamState) reportResponseCommit(contextValue context.Context, headersSent, bodyStarted bool) {
	if committer, ok := state.engine.(responseCommitter); ok {
		if err := committer.SetResponseCommit(contextValue, headersSent, bodyStarted); err != nil {
			state.recordRequestError(err)
			state.markResponseIncomplete()
			panic(http.ErrAbortHandler)
		}
	}
}

// markResponseIncomplete makes local close accounting conservative after a
// host, source, or engine-control failure. A previously attempted EOS cannot
// be represented as a completed response once the host commit is no longer
// acknowledged.
func (state *streamState) markResponseIncomplete() {
	state.mu.Lock()
	state.markResponseIncompleteLocked()
	state.mu.Unlock()
}

func (state *streamState) markResponseIncompleteLocked() {
	state.responseIncomplete = true
	state.responseEOS = false
}

func (state *streamState) responseIsIncomplete() bool {
	state.mu.Lock()
	defer state.mu.Unlock()
	return state.responseIncomplete
}

func (state *streamState) acknowledgeApplied(contextValue context.Context, decision Decision) {
	state.mu.Lock()
	transaction := state.engine
	state.mu.Unlock()
	if reporter, ok := transaction.(outcomeAcknowledger); ok {
		if err := reporter.AcknowledgeApplied(contextValue, decision); err != nil {
			state.recordRequestError(err)
			state.markResponseIncomplete()
			panic(http.ErrAbortHandler)
		}
	}
}

// writeDecision sends the selected pre-commit action to the actual
// ResponseWriter before reporting it to the engine. WriteHeader has no error
// result in net/http, so a complete successful body write is the strongest
// ResponseWriter confirmation available here. The engine receives the outcome
// while its Common commit state is still pre-action. That acknowledgement
// terminates the rule transaction, so the actual commit is retained locally
// before acknowledgement without updating Common's pre-action state.
// A failed or short body write still records only
// commit metadata and deliberately emits no host outcome.
func (state *streamState) writeDecision(contextValue context.Context, target http.ResponseWriter, decision Decision) {
	count, writeErr := writeDecision(target, decision)
	status, _ := normalizeDecision(decision)
	state.mu.Lock()
	state.responseCommitted = true
	state.responseStatus = status
	state.mu.Unlock()
	if writeErr == nil {
		state.acknowledgeApplied(contextValue, decision)
	} else {
		// Preserve the host write failure even if reporting the accepted
		// headers/body also fails. Neither failure proves an applied outcome.
		state.recordRequestError(writeErr)
		state.markResponseIncomplete()
		state.reportResponseCommit(contextValue, true, count > 0)
		panic(http.ErrAbortHandler)
	}
}

func (state *streamState) markRequestEOS() {
	state.mu.Lock()
	state.requestEOS = true
	state.mu.Unlock()
}

func (state *streamState) close(contextValue context.Context) {
	state.mu.Lock()
	defer state.mu.Unlock()
	if state.closed {
		return
	}
	state.closed = true
	summary := Summary{
		TransactionID:       state.metadata.TransactionID,
		RequestHeaderCount:  state.requestHeaderCount,
		ResponseHeaderCount: state.responseHeaderCount,
		RequestBodyChunks:   state.requestBodyChunks,
		ResponseBodyChunks:  state.responseBodyChunks,
		RequestBodyBytes:    state.requestBodyBytes,
		ResponseBodyBytes:   state.responseBodyBytes,
		RequestEOS:          state.requestEOS,
		ResponseEOS:         state.responseEOS,
		ResponseIncomplete:  state.responseIncomplete,
		ResponseCommitted:   state.responseCommitted,
		LateAction:          state.lateAction,
	}
	if closer, ok := state.engine.(interface {
		CloseChecked(context.Context, Summary) error
	}); ok {
		if err := closer.CloseChecked(contextValue, summary); err != nil {
			panic(http.ErrAbortHandler)
		}
	} else {
		state.engine.Close(contextValue, summary)
	}
}

type inspectingRequestBody struct {
	request   *http.Request
	source    io.ReadCloser
	state     *streamState
	closeOnce sync.Once
	closeErr  error
}

func (body *inspectingRequestBody) Read(buffer []byte) (int, error) {
	// Read itself owns the bounded idle/cancel watchdog; callers such as the
	// pre-commit drain must use this method to retain inspection and limits.
	if err := body.state.pendingRequestBlocker(); err != nil {
		return 0, err
	}
	if len(buffer) > body.state.config.MaxRequestChunkBytes {
		buffer = buffer[:body.state.config.MaxRequestChunkBytes]
	}
	count, readErr := body.readWithIdleTimeout(buffer)
	if count > 0 {
		end := errors.Is(readErr, io.EOF)
		if err := body.state.processRequestBody(body.request.Context(), buffer[:count], end); err != nil {
			return 0, err
		}
	}
	if errors.Is(readErr, io.EOF) && count == 0 {
		if err := body.state.processRequestBody(body.request.Context(), nil, true); err != nil {
			return 0, err
		}
	}
	if readErr != nil && !errors.Is(readErr, io.EOF) {
		body.state.recordRequestError(readErr)
	}
	return count, readErr
}

func (body *inspectingRequestBody) Close() error {
	body.closeOnce.Do(func() { body.closeErr = body.source.Close() })
	return body.closeErr
}

func (body *inspectingRequestBody) readWithIdleTimeout(buffer []byte) (int, error) {
	readContext, cancel := context.WithTimeout(body.request.Context(), time.Duration(body.state.config.RequestBodyIdleTimeoutMillis)*time.Millisecond)
	defer cancel()
	var interrupted atomic.Bool
	stop := context.AfterFunc(readContext, func() {
		interrupted.Store(true)
		_ = body.Close()
	})
	count, err := body.source.Read(buffer)
	if !stop() || interrupted.Load() {
		if body.request.Context().Err() != nil {
			return 0, body.request.Context().Err()
		}
		return 0, errors.New("modsecurity native middleware: request body idle timeout")
	}
	return count, err
}

type responseWriter struct {
	request *http.Request
	target  http.ResponseWriter
	state   *streamState

	responseHeadersEvaluated bool
	committed                bool
	finished                 bool
	rejected                 bool
	hijacked                 bool
	// responseIncomplete is set when the wrapped host writer, a source stream,
	// or the body-processing engine reports that it could not complete the
	// response. In particular, it keeps a downstream disconnect, short write,
	// upstream ReadFrom error, or post-commit engine error from being converted
	// into a synthetic response EOS. The transaction is still closed exactly
	// once by ServeHTTP's defer, but the engine never gets a false
	// end-of-stream callback for an incomplete response.
	responseIncomplete bool
	// responseCommitErr records an engine failure after a host response commit.
	// WriteHeader cannot return it, but subsequent writes can stop forwarding
	// data rather than claiming a response the engine could not commit.
	responseCommitErr error
}

func newResponseWriter(request *http.Request, target http.ResponseWriter, state *streamState) *responseWriter {
	return &responseWriter{request: request, target: target, state: state}
}

func (writer *responseWriter) requestContext() context.Context {
	return writer.request.Context()
}

func (writer *responseWriter) Header() http.Header {
	return writer.target.Header()
}

func (writer *responseWriter) Unwrap() http.ResponseWriter {
	return writer.target
}

func (writer *responseWriter) WriteHeader(status int) {
	if writer.committed || writer.rejected {
		return
	}
	if status >= 100 && status < 200 && status != http.StatusSwitchingProtocols {
		if writer.state.config.RequestHoldDirectory != "" {
			// net/http emits transport-level 100 Continue for the held body read.
			// Do not forward application informational headers ahead of Phase 3.
			return
		}
		// Informational headers do not finalize the HTTP response. In
		// particular, 100 Continue must reach the client before any P2 drain.
		// Keep the final P3 and Common commit state untouched; 101 retains
		// the existing final-header/upgrade path.
		if _, err := boundedHeaders(writer.target.Header(), writer.state.config); err != nil {
			writer.writeFailure()
			return
		}
		writer.target.WriteHeader(status)
		return
	}
	if !writer.prepareResponseHeaders(status) {
		return
	}
	writer.commit(status)
}

func (writer *responseWriter) Write(payload []byte) (int, error) {
	if err := writer.state.responseFailure(); err != nil {
		return 0, err
	}
	if writer.responseIncomplete {
		return 0, io.ErrClosedPipe
	}
	if writer.rejected {
		// A pre-commit decision is already visible to the downstream client.
		// Consume the proxy's attempted response stream without forwarding it so
		// its upstream handler does not replace the selected denial with a 5xx.
		return len(payload), nil
	}
	if writer.responseCommitErr != nil {
		return 0, writer.responseCommitErr
	}
	if len(payload) == 0 {
		return writer.writeEmptyResponse()
	}
	written, rejected, err := writer.writeResponseChunks(payload)
	if rejected {
		return len(payload), nil
	}
	return written, err
}

func (writer *responseWriter) writeEmptyResponse() (int, error) {
	writer.WriteHeader(http.StatusOK)
	if err := writer.state.responseFailure(); err != nil {
		return 0, err
	}
	if writer.rejected {
		return 0, ErrResponseRejected
	}
	if writer.responseCommitErr != nil {
		return 0, writer.responseCommitErr
	}
	count, writeErr := writer.target.Write(nil)
	if writeErr != nil {
		writer.markResponseIncomplete()
		return count, writeErr
	}
	if count != 0 {
		writer.markResponseIncomplete()
		return count, io.ErrShortWrite
	}
	return count, nil
}

func (writer *responseWriter) writeResponseChunks(payload []byte) (int, bool, error) {
	if !writer.committed && !writer.prepareResponseHeaders(http.StatusOK) {
		return 0, writer.rejected, ErrResponseRejected
	}
	written := 0
	for len(payload) > 0 {
		chunkLength := len(payload)
		if chunkLength > writer.state.config.MaxResponseChunkBytes {
			chunkLength = writer.state.config.MaxResponseChunkBytes
		}
		count, rejected, err := writer.writeResponseChunk(payload[:chunkLength])
		written += count
		if err != nil || rejected {
			return written, rejected, err
		}
		payload = payload[chunkLength:]
	}
	return written, false, nil
}

func (writer *responseWriter) writeResponseChunk(chunk []byte) (int, bool, error) {
	decision, err := writer.state.processResponseBody(writer.requestContext(), chunk, false, !writer.committed)
	if err != nil {
		if writer.committed {
			writer.markResponseIncomplete()
		} else {
			writer.writeFailure()
			return 0, false, err
		}
		writer.responseIncomplete = true
		panic(http.ErrAbortHandler)
	}
	if decision.disruptive() {
		writer.writeDecision(decision)
		return 0, true, nil
	}
	if !writer.committed {
		writer.commit(http.StatusOK)
		if writer.responseCommitErr != nil {
			return 0, false, writer.responseCommitErr
		}
	}
	if err := writer.state.responseFailure(); err != nil {
		writer.responseIncomplete = true
		return 0, false, err
	}
	count, writeErr := writer.target.Write(chunk)
	var commitErr error
	if count > 0 {
		commitErr = writer.markResponseCommit(0, true, true)
		if err := writer.state.responseFailure(); err != nil {
			writer.markResponseIncomplete()
			return count, false, err
		}
		// Traefik's native forwarding path may otherwise retain a small response
		// chunk until upstream EOS. Flush only bytes the host accepted so a
		// committed streaming response remains observable before upstream EOF.
		if flusher, ok := writer.target.(http.Flusher); ok {
			flusher.Flush()
		}
	}
	if writeErr != nil {
		writer.markResponseIncomplete()
		return count, false, writeErr
	}
	if count != len(chunk) {
		writer.markResponseIncomplete()
		return count, false, io.ErrShortWrite
	}
	if commitErr != nil {
		return count, false, commitErr
	}
	return count, false, nil
}

func (writer *responseWriter) prepareResponseHeaders(status int) bool {
	if writer.committed || writer.rejected || writer.responseHeadersEvaluated {
		return !writer.rejected
	}
	if err := writer.state.ensureRequestEOS(); err != nil {
		if decision, _ := writer.state.pendingRequestResult(); decision.disruptive() {
			writer.writeDecision(decision)
		} else {
			writer.writeFailure()
		}
		return false
	}
	if decision, err := writer.state.pendingRequestResult(); err != nil {
		writer.writeFailure()
		return false
	} else if decision.disruptive() {
		writer.writeDecision(decision)
		return false
	}
	headers, err := boundedHeaders(writer.target.Header(), writer.state.config)
	if err != nil {
		writer.writeFailure()
		return false
	}
	decision, err := writer.state.processResponseHeaders(writer.requestContext(), status, headers)
	if err != nil {
		writer.writeFailure()
		return false
	}
	writer.responseHeadersEvaluated = true
	if decision.disruptive() {
		writer.writeDecision(decision)
		return false
	}
	return status >= 100 && status <= 999
}

func (writer *responseWriter) commit(status int) {
	if writer.committed || writer.rejected {
		return
	}
	writer.target.WriteHeader(status)
	writer.committed = true
	writer.markResponseCommit(status, true, false)
}

func (writer *responseWriter) markResponseCommit(status int, headersSent, bodyStarted bool) error {
	err := writer.state.markResponseCommit(writer.requestContext(), status, headersSent, bodyStarted)
	if err != nil {
		writer.markResponseIncomplete()
		if writer.responseCommitErr == nil {
			writer.responseCommitErr = err
		}
	}
	return err
}

func (writer *responseWriter) markResponseIncomplete() {
	writer.responseIncomplete = true
	writer.state.markResponseIncomplete()
}

func (writer *responseWriter) writeFailure() {
	if writer.committed || writer.rejected {
		return
	}
	writer.clearHeaders()
	writer.target.Header().Set("Content-Type", "text/plain; charset=utf-8")
	writer.target.WriteHeader(http.StatusInternalServerError)
	writer.committed = true
	writer.rejected = true
	const failureBody = "modsecurity middleware evaluation failed\n"
	count, writeErr := writer.target.Write([]byte(failureBody))
	commitErr := writer.state.markResponseCommit(writer.requestContext(), http.StatusInternalServerError, true, count > 0)
	if writeErr != nil || count != len(failureBody) || commitErr != nil {
		writer.markResponseIncomplete()
	}
}

func (writer *responseWriter) writeDecision(decision Decision) {
	if writer.committed || writer.rejected {
		return
	}
	writer.committed = true
	writer.rejected = true
	writer.state.writeDecision(writer.requestContext(), writer.target, decision)
}

func (writer *responseWriter) clearHeaders() {
	for name := range writer.target.Header() {
		writer.target.Header().Del(name)
	}
}

func normalizeDecision(decision Decision) (int, string) {
	if decision.Action == ActionRedirect {
		location, err := url.Parse(decision.Location)
		if err == nil && location.String() != "" && !strings.ContainsAny(decision.Location, "\r\n") {
			status := decision.Status
			if status < 300 || status > 399 {
				status = http.StatusFound
			}
			return status, location.String()
		}
	}
	status := decision.Status
	if status < 400 || status > 599 {
		status = http.StatusForbidden
	}
	return status, ""
}

func writeDecision(target http.ResponseWriter, decision Decision) (int, error) {
	status, location := normalizeDecision(decision)
	for name := range target.Header() {
		target.Header().Del(name)
	}
	if location != "" {
		target.Header().Set("Location", location)
	}
	target.Header().Set("Content-Type", "text/plain; charset=utf-8")
	target.WriteHeader(status)
	count, err := target.Write([]byte("request rejected\n"))
	if err == nil && count != len("request rejected\n") {
		err = io.ErrShortWrite
	}
	return count, err
}

// Flush preserves the http.Flusher surface. If the wrapped writer does not
// implement it, Flush is intentionally a no-op because http.Flusher cannot
// return ErrNotSupported. Unwrap lets http.ResponseController reach the
// underlying writer when it needs richer semantics.
func (writer *responseWriter) Flush() {
	if writer.responseIncomplete {
		panic(http.ErrAbortHandler)
	}
	if !writer.committed && !writer.rejected {
		writer.WriteHeader(http.StatusOK)
	}
	if writer.state.responseFailure() != nil {
		return
	}
	if flusher, ok := writer.target.(http.Flusher); ok {
		flusher.Flush()
	}
}

// Hijack preserves http.Hijacker. A hijacked connection has no inspectable
// HTTP response stream after takeover, so finish intentionally does not invent
// an end-of-stream event or a transport outcome.
func (writer *responseWriter) Hijack() (net.Conn, *bufio.ReadWriter, error) {
	if writer.state.config.RequestHoldDirectory != "" {
		return nil, nil, http.ErrNotSupported
	}
	hijacker, ok := writer.target.(http.Hijacker)
	if !ok {
		return nil, nil, http.ErrNotSupported
	}
	connection, buffer, err := hijacker.Hijack()
	if err == nil {
		writer.hijacked = true
	}
	return connection, buffer, err
}

// confirmStrictH1Abort runs before transaction cleanup, including while an
// ErrAbortHandler panic unwinds. Only the exact late-Strict decision may take
// ownership of an HTTP/1 connection. The ACK follows a successful real Close;
// neither a requested panic nor an arbitrary client disconnect is an ACK.
func (writer *responseWriter) confirmStrictH1Abort() {
	state := writer.state
	state.mu.Lock()
	eligible := state.config.Phase4Mode == "strict" &&
		state.lateAction == "strict_abort_requested" && state.responseCommitted &&
		state.responseIncomplete && !writer.hijacked &&
		(state.metadata.HTTPVersion == "HTTP/1.1" || state.metadata.HTTPVersion == "HTTP/1.0")
	visibleStatus := state.responseStatus
	state.mu.Unlock()
	if !eligible {
		return
	}
	reporter, ok := state.engine.(strictAbortAcknowledger)
	if !ok {
		return
	}
	connection, _, err := writer.Hijack()
	if err != nil || connection == nil {
		return
	}
	if err := connection.Close(); err != nil {
		state.recordRequestError(err)
		return
	}
	// Hijack/Close may cancel request.Context. This bounded control exchange
	// uses the existing private engine transaction and never invents HTTP EOS.
	ackContext, cancel := context.WithTimeout(context.Background(), udsDefaultTimeout)
	defer cancel()
	if err := reporter.AcknowledgeStrictAbort(ackContext, visibleStatus); err != nil {
		state.recordRequestError(err)
		return
	}
	state.mu.Lock()
	state.lateAction = "strict_abort_acknowledged"
	state.mu.Unlock()
}

// Push preserves http.Pusher without changing push semantics.
func (writer *responseWriter) Push(target string, options *http.PushOptions) error {
	pusher, ok := writer.target.(http.Pusher)
	if !ok {
		return http.ErrNotSupported
	}
	return pusher.Push(target, options)
}

// ReadFrom preserves io.ReaderFrom while retaining bounded inspection. Before
// commitment it reads exactly one bounded chunk, evaluates it, and then uses
// the wrapped writer's ReaderFrom for the remaining stream when available.
// That avoids full-response buffering and retains the underlying fast path for
// all but the bounded first chunk.
func (writer *responseWriter) consumeInitialReadFromChunk(source io.Reader) (int64, bool, bool, error) {
	if writer.committed {
		return 0, false, true, nil
	}
	first := make([]byte, writer.state.config.MaxResponseChunkBytes)
	count, readErr := source.Read(first)
	total, writeErr := writer.writeInitialReadFromBytes(first[:count], count)
	if writeErr != nil {
		return total, true, false, writeErr
	}
	if errors.Is(readErr, io.EOF) {
		return total, true, false, nil
	}
	if readErr != nil {
		// A source error, including one paired with accepted bytes, is not a
		// normal end of the response stream. Avoid a later synthetic EOS.
		writer.markResponseIncomplete()
		return total, true, false, readErr
	}
	if writer.rejected {
		count, err := io.Copy(io.Discard, source)
		return total + count, true, false, err
	}
	if count == 0 {
		// A legal zero-progress read does not establish a host commitment or
		// evaluate response headers. Keep the wrapped write path so a
		// pre-commit decision cannot be bypassed by ReaderFrom delegation.
		return total, false, false, nil
	}
	return total, false, true, nil
}

func (writer *responseWriter) writeInitialReadFromBytes(first []byte, count int) (int64, error) {
	if count == 0 {
		return 0, nil
	}
	written, err := writer.Write(first)
	if err != nil {
		return int64(written), err
	}
	if written != count {
		return int64(written), io.ErrShortWrite
	}
	return int64(written), nil
}

func (writer *responseWriter) ReadFrom(source io.Reader) (int64, error) {
	if err := writer.state.responseFailure(); err != nil {
		return 0, err
	}
	if writer.responseIncomplete {
		return 0, io.ErrClosedPipe
	}
	if writer.rejected {
		return io.Copy(io.Discard, source)
	}
	total, complete, canDelegate, err := writer.consumeInitialReadFromChunk(source)
	if complete {
		return total, err
	}

	if canDelegate {
		if readerFrom, ok := writer.target.(io.ReaderFrom); ok {
			inspected := &responseInspectionReader{source: source, writer: writer}
			count, err := readerFrom.ReadFrom(inspected)
			var commitErr error
			if count > 0 {
				commitErr = writer.markResponseCommit(0, true, true)
			}
			if err != nil {
				// ReaderFrom may surface either an upstream read failure or a
				// downstream write failure.  Neither is evidence that the response
				// reached EOS, so do not send a later synthetic EOS callback.
				writer.markResponseIncomplete()
			}
			if err != nil {
				return total + count, err
			}
			return total + count, commitErr
		}
	}
	count, err := copyIntoWriter(writer, source)
	if err != nil {
		writer.markResponseIncomplete()
	}
	return total + count, err
}

type responseInspectionReader struct {
	source io.Reader
	writer *responseWriter
}

func (reader *responseInspectionReader) Read(buffer []byte) (int, error) {
	if len(buffer) > reader.writer.state.config.MaxResponseChunkBytes {
		buffer = buffer[:reader.writer.state.config.MaxResponseChunkBytes]
	}
	count, readErr := reader.source.Read(buffer)
	if count > 0 {
		_, err := reader.writer.state.processResponseBody(reader.writer.requestContext(), buffer[:count], false, false)
		if err != nil {
			return 0, err
		}
	}
	if errors.Is(readErr, io.EOF) && count == 0 {
		if reader.writer.state.responseIsIncomplete() {
			return count, readErr
		}
		_, err := reader.writer.state.processResponseBody(reader.writer.requestContext(), nil, true, false)
		if err != nil {
			return 0, err
		}
	}
	return count, readErr
}

func copyIntoWriter(writer *responseWriter, source io.Reader) (int64, error) {
	buffer := make([]byte, writer.state.config.MaxResponseChunkBytes)
	var total int64
	for {
		count, readErr := source.Read(buffer)
		if count > 0 {
			written, writeErr := writer.Write(buffer[:count])
			total += int64(written)
			if writeErr != nil {
				return total, writeErr
			}
			if written != count {
				return total, io.ErrShortWrite
			}
		}
		if errors.Is(readErr, io.EOF) {
			return total, nil
		}
		if readErr != nil {
			return total, readErr
		}
	}
}

func (writer *responseWriter) finish() {
	if writer.finished || writer.hijacked {
		return
	}
	writer.finished = true
	if writer.rejected {
		return
	}
	if writer.responseIncomplete || writer.state.responseIsIncomplete() || writer.state.responseFailure() != nil {
		// An incomplete host stream must escape normal handler completion even
		// when the downstream handler ignored its Write/ReadFrom error.
		writer.markResponseIncomplete()
		panic(http.ErrAbortHandler)
	}
	if !writer.committed {
		if !writer.prepareResponseHeaders(http.StatusOK) {
			return
		}
		decision, err := writer.state.processResponseBody(writer.requestContext(), nil, true, true)
		if err != nil {
			writer.markResponseIncomplete()
			writer.writeFailure()
			return
		}
		if decision.disruptive() {
			writer.writeDecision(decision)
			return
		}
		writer.commit(http.StatusOK)
		return
	}

	_, err := writer.state.processResponseBody(writer.requestContext(), nil, true, false)
	if err != nil {
		// Stop the host handler without inventing a replacement status or an
		// observed transport outcome. net/http owns the abort/reset behavior.
		writer.markResponseIncomplete()
		panic(http.ErrAbortHandler)
	}
}

func boundedHeaders(header http.Header, config Config) ([]Header, error) {
	names := make([]string, 0, len(header))
	for name := range header {
		names = append(names, name)
	}
	sort.Strings(names)
	values := make([]Header, 0, len(header))
	totalBytes := 0
	for _, name := range names {
		if !validHeaderName(name) {
			return nil, errors.New("invalid header name")
		}
		for _, value := range header[name] {
			if !validHeaderValue(value) {
				return nil, errors.New("invalid header value")
			}
			if len(values) >= config.MaxHeaderCount {
				return nil, errors.New("header count exceeds middleware limit")
			}
			totalBytes += len(name) + len(value)
			if totalBytes > config.MaxHeaderBytes {
				return nil, errors.New("header bytes exceed middleware limit")
			}
			values = append(values, Header{Name: name, Value: value})
		}
	}
	return values, nil
}

// boundedRequestHeaders includes the authority from net/http's separate Host
// field when the incoming Header map does not contain an ordinary Host entry.
// Server requests normally omit Host from Header, but ModSecurity evaluates
// it as REQUEST_HEADERS:Host. An ordinary Host entry must exactly match the
// parsed authority; accepting disagreeing representations would let metadata
// and rule input describe different request authorities.
func boundedRequestHeaders(header http.Header, authority string, config Config) ([]Header, error) {
	if authority == "" {
		return nil, errors.New("missing Host authority")
	}
	if invalidHostAuthority(authority) {
		return nil, errors.New("invalid Host authority")
	}
	hostEntries := 0
	hostValue := ""
	for name, values := range header {
		if !strings.EqualFold(name, "Host") {
			continue
		}
		hostEntries += len(values)
		if len(values) == 1 {
			hostValue = values[0]
		}
	}
	if hostEntries > 1 {
		return nil, errors.New("ambiguous Host header")
	}
	if hostEntries == 1 {
		if invalidHostAuthority(hostValue) || hostValue != authority {
			return nil, errors.New("conflicting Host header")
		}
		return boundedHeaders(header, config)
	}
	withHost := make(http.Header, len(header)+1)
	for name, values := range header {
		withHost[name] = append([]string(nil), values...)
	}
	withHost["Host"] = []string{authority}
	return boundedHeaders(withHost, config)
}

func invalidHostAuthority(value string) bool {
	if !utf8.ValidString(value) {
		return true
	}
	if strings.TrimSpace(value) != value {
		return true
	}
	if strings.IndexFunc(value, func(r rune) bool {
		return r < 0x20 || r == 0x7f || unicode.IsSpace(r)
	}) >= 0 {
		return true
	}
	if !strings.Contains(value, ":") {
		return false
	}
	if strings.HasPrefix(value, "[") && strings.HasSuffix(value, "]") {
		return net.ParseIP(strings.TrimSuffix(strings.TrimPrefix(value, "["), "]")) == nil
	}
	host, portText, err := net.SplitHostPort(value)
	if err != nil || host == "" || portText == "" {
		return true
	}
	_, err = strconv.ParseUint(portText, 10, 16)
	return err != nil
}

func validHeaderName(value string) bool {
	if value == "" {
		return false
	}
	for index := 0; index < len(value); index++ {
		character := value[index]
		if (character >= 'a' && character <= 'z') ||
			(character >= 'A' && character <= 'Z') ||
			(character >= '0' && character <= '9') {
			continue
		}
		switch character {
		case '!', '#', '$', '%', '&', '\'', '*', '+', '-', '.', '^', '_', '`', '|', '~':
			continue
		default:
			return false
		}
	}
	return true
}

func validHeaderValue(value string) bool {
	if !utf8.ValidString(value) {
		return false
	}
	for index := 0; index < len(value); index++ {
		if value[index] < 0x20 || value[index] == 0x7f {
			return false
		}
	}
	return true
}

var (
	_ http.ResponseWriter = (*responseWriter)(nil)
	_ http.Flusher        = (*responseWriter)(nil)
	_ http.Hijacker       = (*responseWriter)(nil)
	_ http.Pusher         = (*responseWriter)(nil)
	_ io.ReaderFrom       = (*responseWriter)(nil)
)

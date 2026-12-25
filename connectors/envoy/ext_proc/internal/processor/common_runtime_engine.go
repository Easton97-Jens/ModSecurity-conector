// SPDX-License-Identifier: Apache-2.0

//go:build libmodsecurity

package processor

/*
#include <stdlib.h>
#include "common_runtime_bridge.h"
*/
import "C"

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unsafe"
)

const commonRuntimeErrorBufferSize = 512

const (
	commonRuntimePhase4ModeUnset  = int(C.MSC_ENVOY_EXT_PROC_PHASE4_MODE_UNSET)
	commonRuntimePhase4ModeOff    = int(C.MSC_ENVOY_EXT_PROC_PHASE4_MODE_OFF)
	commonRuntimePhase4ModeSafe   = int(C.MSC_ENVOY_EXT_PROC_PHASE4_MODE_SAFE)
	commonRuntimePhase4ModeStrict = int(C.MSC_ENVOY_EXT_PROC_PHASE4_MODE_STRICT)
)

// ErrCommonRuntimeShutdownTimeout means runtime shutdown did not finish
// before its deadline. Native CGo calls cannot be interrupted
// safely; the process must terminate for a supervisor restart.
var ErrCommonRuntimeShutdownTimeout = errors.New("Common runtime shutdown timed out; controlled process restart required")

// CommonRuntimeEngine is the Envoy-specific, CGo-backed adapter for the
// checked-in Common Runtime. It holds one libmodsecurity engine and opens one
// native Common transaction for each ext_proc Process stream. The engine mutex
// protects registration and lifetime only; independent transactions evaluate
// concurrently and each transaction serializes its own native calls.
type CommonRuntimeEngine struct {
	mu           sync.Mutex
	runtime      *C.msc_envoy_ext_proc_runtime
	phase4Mode   int
	closed       bool
	closing      atomic.Bool
	transactions map[*commonRuntimeTransaction]struct{}
	failureMu    sync.Mutex
	terminalErr  error
	destructorMu sync.Mutex
	destructor   func()
	destroyDone  chan struct{}
	destroyed    bool
}

// NewCommonRuntimeEngine creates a real Common/libmodsecurity runtime from a
// connector-local runtime configuration. The C ABI admits streaming and
// buffered request bodies, and requires streaming response bodies.
func NewCommonRuntimeEngine(configPath string) (*CommonRuntimeEngine, error) {
	if strings.TrimSpace(configPath) == "" {
		return nil, fmt.Errorf("Common runtime config path is required")
	}
	cConfigPath := C.CString(configPath)
	defer C.free(unsafe.Pointer(cConfigPath))
	var runtime *C.msc_envoy_ext_proc_runtime
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_runtime_create(cConfigPath, &runtime, &nativeError[0], C.size_t(len(nativeError))) != 1 {
		return nil, fmt.Errorf("create Common runtime: %s", nativeErrorText(nativeError[:]))
	}
	if runtime == nil {
		return nil, fmt.Errorf("create Common runtime returned no runtime")
	}
	phase4Mode := int(C.msc_envoy_ext_proc_runtime_phase4_mode(runtime))
	if phase4Mode == commonRuntimePhase4ModeUnset {
		C.msc_envoy_ext_proc_runtime_destroy(&runtime)
		return nil, fmt.Errorf("create Common runtime returned an unset phase4 policy")
	}
	nativeRuntime := runtime
	return &CommonRuntimeEngine{
		runtime:      runtime,
		phase4Mode:   phase4Mode,
		transactions: make(map[*commonRuntimeTransaction]struct{}),
		destructor: func() {
			C.msc_envoy_ext_proc_runtime_destroy(&nativeRuntime)
		},
	}, nil
}

// ValidateLateActionPolicy rejects a service policy that would otherwise
// silently disagree with the already parsed Common runtime. Strict requires a
// strict Common mode; conversely, a strict Common mode must not be relabelled
// as safe or off by the service adapter.
func (engine *CommonRuntimeEngine) ValidateLateActionPolicy(policy LateActionPolicy) error {
	if engine == nil {
		return fmt.Errorf("Common runtime engine is nil")
	}
	engine.mu.Lock()
	defer engine.mu.Unlock()
	if engine.closed || engine.runtime == nil {
		return fmt.Errorf("Common runtime engine is closed")
	}
	switch policy {
	case LateActionStrict:
		if engine.phase4Mode != commonRuntimePhase4ModeStrict {
			return fmt.Errorf("late_action_policy=strict requires phase4_mode=strict, got phase4_mode=%s", commonRuntimePhase4ModeName(engine.phase4Mode))
		}
	case LateActionOff, LateActionSafe:
		if engine.phase4Mode == commonRuntimePhase4ModeStrict {
			return fmt.Errorf("phase4_mode=strict requires late_action_policy=strict")
		}
	default:
		return fmt.Errorf("unknown late_action_policy=%q", policy)
	}
	return nil
}

func commonRuntimePhase4ModeName(mode int) string {
	switch mode {
	case commonRuntimePhase4ModeOff:
		return "off"
	case commonRuntimePhase4ModeSafe:
		return "safe"
	case commonRuntimePhase4ModeStrict:
		return "strict"
	default:
		return "unset"
	}
}

// Close releases the libmodsecurity engine after every stream transaction has
// completed, bounded by ctx. The native destructor is handed to a dedicated
// worker because a CGo call cannot be safely interrupted. Once handed off,
// the engine remains permanently unavailable until the destructor returns;
// this prevents reuse or a second free after a shutdown timeout.
func (engine *CommonRuntimeEngine) Close(ctx context.Context) error {
	if engine == nil {
		return nil
	}
	ctx = commonRuntimeContext(ctx)
	engine.closing.Store(true)
	if err := lockCommonRuntimeMutex(ctx, &engine.mu); err != nil {
		return fmt.Errorf("%w: %v", ErrCommonRuntimeShutdownTimeout, err)
	}
	if engine.closed {
		engine.mu.Unlock()
		return nil
	}
	if err := engine.terminalFailure(); err != nil {
		engine.mu.Unlock()
		return fmt.Errorf("cannot close Common runtime after unsafe transaction cleanup: %w", err)
	}
	if active := len(engine.transactions); active != 0 {
		engine.mu.Unlock()
		return fmt.Errorf("cannot close Common runtime with %d active transactions", active)
	}
	engine.destructorMu.Lock()
	if engine.destroyDone == nil {
		engine.destroyDone = make(chan struct{})
		destroy := engine.destructor
		done := engine.destroyDone
		if destroy == nil {
			engine.destroyed = true
			close(done)
		} else {
			go func() {
				destroy()
				engine.destructorMu.Lock()
				engine.destroyed = true
				close(done)
				engine.destructorMu.Unlock()
			}()
		}
	}
	done := engine.destroyDone
	destroyed := engine.destroyed
	engine.destructorMu.Unlock()
	engine.mu.Unlock()

	if !destroyed {
		select {
		case <-done:
		case <-ctx.Done():
			return fmt.Errorf("%w: %v", ErrCommonRuntimeShutdownTimeout, ctx.Err())
		}
	}
	engine.mu.Lock()
	defer engine.mu.Unlock()
	engine.destructorMu.Lock()
	defer engine.destructorMu.Unlock()
	if !engine.destroyed {
		return fmt.Errorf("%w: destructor completion state unavailable", ErrCommonRuntimeShutdownTimeout)
	}
	engine.runtime = nil
	engine.closed = true
	return nil
}

func (engine *CommonRuntimeEngine) Open(ctx context.Context, metadata StreamMetadata) (Transaction, error) {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	if engine == nil {
		return nil, fmt.Errorf("Common runtime engine is nil")
	}
	if engine.closing.Load() {
		return nil, fmt.Errorf("Common runtime engine is shutting down")
	}
	if err := lockCommonRuntimeMutex(ctx, &engine.mu); err != nil {
		return nil, err
	}
	defer engine.mu.Unlock()
	if engine.closed || engine.runtime == nil || engine.closing.Load() {
		return nil, fmt.Errorf("Common runtime engine is closed")
	}
	transaction := &commonRuntimeTransaction{engine: engine, runtime: engine.runtime, metadata: metadata}
	engine.transactions[transaction] = struct{}{}
	return transaction, nil
}

type commonRuntimeTransaction struct {
	engine *CommonRuntimeEngine
	// Immutable while registered. Engine destruction requires an empty map,
	// and registration is removed only after the last native cleanup returns.
	runtime  *C.msc_envoy_ext_proc_runtime
	metadata StreamMetadata

	operationOnce sync.Once
	operationGate chan struct{}
	native        *C.msc_envoy_ext_proc_transaction
	begun         bool
	closed        bool

	transactionID string
	idMu          sync.RWMutex
	cleanupMu     sync.Mutex
	cleanupErr    error
}

func (transaction *commonRuntimeTransaction) ProcessHeaders(ctx context.Context, direction Direction, headers []Header, endOfStream bool) (Decision, error) {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return Decision{}, err
	}
	if transaction == nil || transaction.engine == nil {
		return Decision{}, fmt.Errorf("Common transaction is nil")
	}
	if err := transaction.lockOperation(ctx); err != nil {
		return Decision{}, err
	}
	defer transaction.unlockOperation()
	if err := transaction.assertUsableLocked(ctx); err != nil {
		return Decision{}, err
	}
	if direction == DirectionRequest {
		return transaction.processRequestHeadersLocked(headers, endOfStream)
	}
	return transaction.processResponseHeadersLocked(direction, headers, endOfStream)
}

func (transaction *commonRuntimeTransaction) processRequestHeadersLocked(headers []Header, endOfStream bool) (Decision, error) {
	if transaction.begun {
		return Decision{}, fmt.Errorf("duplicate Common request headers")
	}
	request, cleanup, err := newCommonRequest(transaction.metadata, headers)
	if err != nil {
		return Decision{}, err
	}
	defer cleanup()
	var native *C.msc_envoy_ext_proc_transaction
	var nativeDecision C.msc_envoy_ext_proc_decision
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_transaction_begin(transaction.runtime,
		request.value, cBoolean(endOfStream), &native, &nativeDecision,
		&nativeError[0], C.size_t(len(nativeError))) != 1 {
		return Decision{}, fmt.Errorf("Common request headers: %s", nativeErrorText(nativeError[:]))
	}
	if native == nil {
		return Decision{}, fmt.Errorf("Common request headers returned no transaction")
	}
	transaction.native = native
	transaction.begun = true
	transaction.updateTransactionIDLocked()
	return commonDecision(nativeDecision), nil
}

func (transaction *commonRuntimeTransaction) processResponseHeadersLocked(direction Direction, headers []Header, endOfStream bool) (Decision, error) {
	if direction != DirectionResponse || !transaction.begun || transaction.native == nil {
		return Decision{}, fmt.Errorf("response headers before Common request transaction")
	}
	response, cleanup, err := newCommonResponse(transaction.metadata.Request.Protocol, headers)
	if err != nil {
		return Decision{}, err
	}
	defer cleanup()
	var nativeDecision C.msc_envoy_ext_proc_decision
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_transaction_process_response_headers(transaction.native,
		response.value, cBoolean(endOfStream), &nativeDecision,
		&nativeError[0], C.size_t(len(nativeError))) != 1 {
		return Decision{}, fmt.Errorf("Common response headers: %s", nativeErrorText(nativeError[:]))
	}
	transaction.updateTransactionIDLocked()
	return commonDecision(nativeDecision), nil
}

func (transaction *commonRuntimeTransaction) ProcessBody(ctx context.Context, direction Direction, body []byte, endOfStream bool) (Decision, error) {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return Decision{}, err
	}
	if transaction == nil || transaction.engine == nil {
		return Decision{}, fmt.Errorf("Common transaction is nil")
	}
	if err := transaction.lockOperation(ctx); err != nil {
		return Decision{}, err
	}
	defer transaction.unlockOperation()
	if err := transaction.assertUsableLocked(ctx); err != nil {
		return Decision{}, err
	}
	if !transaction.begun || transaction.native == nil {
		return Decision{}, fmt.Errorf("Common body before request headers")
	}
	if direction != DirectionRequest && direction != DirectionResponse {
		return Decision{}, fmt.Errorf("unsupported Common body direction %q", direction)
	}
	var nativeBody unsafe.Pointer
	if len(body) > 0 {
		nativeBody = C.CBytes(body)
		defer C.free(nativeBody)
	}
	nativeRequest := C.msc_envoy_ext_proc_body{
		response_direction: cBoolean(direction == DirectionResponse),
		body:               (*C.uchar)(nativeBody),
		body_size:          C.size_t(len(body)),
		end_of_stream:      cBoolean(endOfStream),
	}
	var nativeDecision C.msc_envoy_ext_proc_decision
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_transaction_process_body(transaction.native, &nativeRequest,
		&nativeDecision, &nativeError[0],
		C.size_t(len(nativeError))) != 1 {
		return Decision{}, fmt.Errorf("Common %s body: %s", direction, nativeErrorText(nativeError[:]))
	}
	transaction.updateTransactionIDLocked()
	return commonDecision(nativeDecision), nil
}

// MarkResponseCommitted records a response-header CONTINUE only after its
// matching gRPC response was successfully written to Envoy. It deliberately
// does not claim that a downstream byte was observed.
func (transaction *commonRuntimeTransaction) MarkResponseCommitted(ctx context.Context) error {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return err
	}
	if transaction == nil || transaction.engine == nil {
		return fmt.Errorf("Common transaction is nil")
	}
	if err := transaction.lockOperation(ctx); err != nil {
		return err
	}
	defer transaction.unlockOperation()
	if err := transaction.assertUsableLocked(ctx); err != nil {
		return err
	}
	if !transaction.begun || transaction.native == nil {
		return fmt.Errorf("Common response commit before request headers")
	}
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_transaction_mark_response_committed_checked(transaction.native,
		0, &nativeError[0], C.size_t(len(nativeError))) != 1 {
		return fmt.Errorf("Common response commitment: %s", nativeErrorText(nativeError[:]))
	}
	return nil
}

// RecordHostAction writes the Common Runtime's host-confirmed outcome only
// after this adapter successfully sent the matching ext_proc response. The
// C ABI retains the original disruptive decision internally; this method never
// reserializes a request/response payload into an adapter-local event.
func (transaction *commonRuntimeTransaction) RecordHostAction(ctx context.Context, action HostAction) error {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return err
	}
	if transaction == nil || transaction.engine == nil {
		return fmt.Errorf("Common transaction is nil")
	}
	if action.VisibleStatus < 100 || action.VisibleStatus > 599 {
		return fmt.Errorf("Common host action has invalid visible status")
	}
	if strings.TrimSpace(action.TransportResult) == "" || len(action.TransportResult) > 63 || strings.IndexByte(action.TransportResult, 0) >= 0 {
		return fmt.Errorf("Common host action has invalid transport result")
	}
	var nativeAction C.int
	switch action.Action {
	case AppliedActionDeny:
		nativeAction = C.MSC_ENVOY_EXT_PROC_DENY
	case AppliedActionRedirect:
		nativeAction = C.MSC_ENVOY_EXT_PROC_REDIRECT
	case AppliedActionLogOnly:
		nativeAction = C.MSC_ENVOY_EXT_PROC_LOG_ONLY
	default:
		return fmt.Errorf("unsupported Common host action %q", action.Action)
	}
	cTransportResult := C.CString(action.TransportResult)
	defer C.free(unsafe.Pointer(cTransportResult))
	if err := transaction.lockOperation(ctx); err != nil {
		return err
	}
	defer transaction.unlockOperation()
	if err := transaction.assertUsableLocked(ctx); err != nil {
		return err
	}
	if !transaction.begun || transaction.native == nil {
		return fmt.Errorf("Common host action before request headers")
	}
	var nativeError [commonRuntimeErrorBufferSize]C.char
	if C.msc_envoy_ext_proc_transaction_record_host_action(transaction.native,
		nativeAction, C.int(action.VisibleStatus), cTransportResult, &nativeError[0],
		C.size_t(len(nativeError))) != 1 {
		return fmt.Errorf("Common host action: %s", nativeErrorText(nativeError[:]))
	}
	return nil
}

func (transaction *commonRuntimeTransaction) TransactionID() string {
	if transaction == nil {
		return ""
	}
	transaction.idMu.RLock()
	defer transaction.idMu.RUnlock()
	return transaction.transactionID
}

func (transaction *commonRuntimeTransaction) Close(ctx context.Context, summary Summary) {
	if transaction == nil || transaction.engine == nil {
		return
	}
	ctx = commonRuntimeContext(ctx)
	if err := transaction.lockOperation(ctx); err != nil {
		failure := fmt.Errorf("%w: %w", ErrCommonRuntimeTransactionCleanupTimeout, err)
		transaction.setCleanupFailure(failure)
		transaction.engine.markTerminalFailure(failure)
		return
	}
	defer transaction.unlockOperation()
	if transaction.closed {
		return
	}
	if err := lockCommonRuntimeMutex(ctx, &transaction.engine.mu); err != nil {
		failure := fmt.Errorf("%w: %w", ErrCommonRuntimeTransactionCleanupTimeout, err)
		transaction.setCleanupFailure(failure)
		transaction.engine.markTerminalFailure(failure)
		return
	}
	runtimeAvailable := !transaction.engine.closed && transaction.engine.runtime != nil
	transaction.engine.mu.Unlock()
	if transaction.native != nil && runtimeAvailable {
		transaction.closeNativeLocked(summary.CloseReason)
	}
	transaction.closed = true
	transaction.engine.mu.Lock()
	delete(transaction.engine.transactions, transaction)
	transaction.engine.mu.Unlock()
}

// closeNativeLocked finishes and releases the native transaction and keeps the
// first failure. The caller holds the operation lock.
func (transaction *commonRuntimeTransaction) closeNativeLocked(reason CloseReason) {
	var nativeError [commonRuntimeErrorBufferSize]C.char
	// Explicit observed composite expiry/restart or companion transport
	// termination supplies a typed cause. Unknown closes retain the EOS gate.
	// A transaction that already failed keeps its first cause.
	if cause := commonRuntimeObservedCloseCause(reason); cause != C.MSC_ENVOY_EXT_PROC_CLOSE_UNOBSERVED &&
		C.msc_envoy_ext_proc_transaction_failure_code(transaction.native) == C.MSCONNECTOR_ERROR_NONE {
		if C.msc_envoy_ext_proc_transaction_observed_close(transaction.native, cause,
			&nativeError[0], C.size_t(len(nativeError))) != 1 {
			transaction.setCleanupFailure(fmt.Errorf("Common runtime %s: %s", reason, nativeErrorText(nativeError[:])))
		}
	}
	var finishCode C.int
	retainedCode := C.msc_envoy_ext_proc_transaction_failure_code(transaction.native)
	closed := C.msc_envoy_ext_proc_transaction_close_checked(transaction.native,
		&nativeError[0], C.size_t(len(nativeError)), &finishCode)
	// A peer can cause a phase error, for example with a response before the
	// end of the request body. If the finish then succeeds, its event was
	// delivered and the error stays local to this transaction.
	if finishCode == C.MSCONNECTOR_ERROR_PHASE_SEQUENCE ||
		(finishCode == C.MSCONNECTOR_ERROR_NONE && retainedCode == C.MSCONNECTOR_ERROR_PHASE_SEQUENCE) {
		transaction.setCleanupFailure(fmt.Errorf("%w: %s", ErrTransactionFinishPhaseSequence, nativeErrorText(nativeError[:])))
	} else if finishCode != C.MSCONNECTOR_ERROR_NONE {
		transaction.setCleanupFailure(fmt.Errorf("Common runtime finish: %s", nativeErrorText(nativeError[:])))
	} else if closed != 1 {
		// The finish succeeded, so the terminal event was delivered. An event
		// sink failure would have been repeated by the finish.
		transaction.setCleanupFailure(fmt.Errorf("%w: %s", ErrTransactionFailed, nativeErrorText(nativeError[:])))
	}
	transaction.native = nil
}

func commonRuntimeObservedCloseCause(reason CloseReason) C.msc_envoy_ext_proc_observed_close_cause {
	switch reason {
	case CloseReason("timeout"):
		return C.MSC_ENVOY_EXT_PROC_CLOSE_TIMEOUT
	case CloseReason("restart"):
		return C.MSC_ENVOY_EXT_PROC_CLOSE_RESTART
	case CloseReason("companion_transport_closed"):
		return C.MSC_ENVOY_EXT_PROC_CLOSE_COMPANION_TRANSPORT
	default:
		return C.MSC_ENVOY_EXT_PROC_CLOSE_UNOBSERVED
	}
}

func (transaction *commonRuntimeTransaction) setCleanupFailure(err error) {
	transaction.cleanupMu.Lock()
	defer transaction.cleanupMu.Unlock()
	if transaction.cleanupErr == nil {
		transaction.cleanupErr = err
	}
}

// markTerminalFailure prevents new native work as soon as a transaction cannot
// be safely cleaned up. It deliberately does not acquire the transaction gate:
// that gate may be held by the uninterruptible CGo call which made cleanup
// unsafe in the first place.
func (engine *CommonRuntimeEngine) markTerminalFailure(err error) {
	if engine == nil || err == nil {
		return
	}
	engine.closing.Store(true)
	engine.failureMu.Lock()
	defer engine.failureMu.Unlock()
	if engine.terminalErr == nil {
		engine.terminalErr = err
	}
}

func (engine *CommonRuntimeEngine) terminalFailure() error {
	if engine == nil {
		return nil
	}
	engine.failureMu.Lock()
	defer engine.failureMu.Unlock()
	return engine.terminalErr
}

// CleanupFailure lets the stream owner propagate a bounded native cleanup
// failure without freeing native memory that may still be in use. The process
// must be terminated/restarted if an already-entered native C call remains
// uninterruptible; Go cannot safely cancel such a CGo call in place.
func (transaction *commonRuntimeTransaction) CleanupFailure() error {
	if transaction == nil {
		return nil
	}
	transaction.cleanupMu.Lock()
	defer transaction.cleanupMu.Unlock()
	return transaction.cleanupErr
}

func commonRuntimeContext(ctx context.Context) context.Context {
	if ctx == nil {
		return context.Background()
	}
	return ctx
}

// lockCommonRuntimeMutex bounds waits for short engine bookkeeping. Native
// calls never hold this mutex. If it returns nil, the caller owns mutex.
func lockCommonRuntimeMutex(ctx context.Context, mutex *sync.Mutex) error {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return err
	}
	if mutex.TryLock() {
		if err := ctx.Err(); err != nil {
			mutex.Unlock()
			return err
		}
		return nil
	}
	poll := time.NewTicker(time.Millisecond)
	defer poll.Stop()
	for {
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-poll.C:
			if mutex.TryLock() {
				if err := ctx.Err(); err != nil {
					mutex.Unlock()
					return err
				}
				return nil
			}
		}
	}
}

// lockOperation grants exclusive ownership of this transaction's phases and
// cleanup. A capacity-one channel lets contending callers wait on cancellation
// directly; independent transactions do not share this gate. sync.Once makes
// concurrent first use safe without requiring a separately initialized gate.
func (transaction *commonRuntimeTransaction) lockOperation(ctx context.Context) error {
	ctx = commonRuntimeContext(ctx)
	if err := ctx.Err(); err != nil {
		return err
	}
	transaction.operationOnce.Do(func() {
		transaction.operationGate = make(chan struct{}, 1)
	})
	select {
	case transaction.operationGate <- struct{}{}:
		if err := ctx.Err(); err != nil {
			transaction.unlockOperation()
			return err
		}
		return nil
	case <-ctx.Done():
		return ctx.Err()
	}
}

func (transaction *commonRuntimeTransaction) unlockOperation() {
	<-transaction.operationGate
}

// The caller owns the transaction gate. Registration prevents destruction
// after the short engine check and throughout the subsequent native call.
func (transaction *commonRuntimeTransaction) assertUsableLocked(ctx context.Context) error {
	if transaction.closed {
		return fmt.Errorf("Common transaction is closed")
	}
	if err := lockCommonRuntimeMutex(ctx, &transaction.engine.mu); err != nil {
		return err
	}
	defer transaction.engine.mu.Unlock()
	if transaction.engine.closed || transaction.engine.runtime == nil {
		return fmt.Errorf("Common runtime engine is closed")
	}
	if transaction.engine.closing.Load() {
		return fmt.Errorf("Common runtime engine is shutting down")
	}
	return nil
}

func (transaction *commonRuntimeTransaction) updateTransactionIDLocked() {
	if transaction.native == nil {
		return
	}
	if nativeID := C.msc_envoy_ext_proc_transaction_id(transaction.native); nativeID != nil {
		transaction.idMu.Lock()
		transaction.transactionID = C.GoString(nativeID)
		transaction.idMu.Unlock()
	}
}

func commonDecision(native C.msc_envoy_ext_proc_decision) Decision {
	switch int(native.action) {
	case int(C.MSC_ENVOY_EXT_PROC_ALLOW):
		return Decision{Action: ActionAllow, RuleID: C.GoString(&native.rule_id[0])}
	case int(C.MSC_ENVOY_EXT_PROC_REDIRECT):
		return Decision{Action: ActionRedirect, Status: int(native.status), RuleID: C.GoString(&native.rule_id[0]), RedirectURL: C.GoString(&native.redirect_url[0])}
	default:
		return Decision{Action: ActionDeny, Status: int(native.status), RuleID: C.GoString(&native.rule_id[0])}
	}
}

func cBoolean(value bool) C.int {
	if value {
		return 1
	}
	return 0
}

func nativeErrorText(value []C.char) string {
	if len(value) == 0 {
		return "unknown Common runtime error"
	}
	text := strings.TrimSpace(C.GoString(&value[0]))
	if text == "" {
		return "unknown Common runtime error"
	}
	return text
}

type commonCHeaders struct {
	values      []C.msc_envoy_ext_proc_header
	native      *C.msc_envoy_ext_proc_header
	allocations []unsafe.Pointer
}

func newCommonCHeaders(headers []Header) (*commonCHeaders, error) {
	normalHeaders := 0
	for _, header := range headers {
		if !strings.HasPrefix(header.Name, ":") {
			normalHeaders++
		}
	}
	converted := &commonCHeaders{}
	if normalHeaders > 0 {
		converted.native = (*C.msc_envoy_ext_proc_header)(C.calloc(C.size_t(normalHeaders), C.size_t(C.sizeof_msc_envoy_ext_proc_header)))
		if converted.native == nil {
			return nil, fmt.Errorf("allocate Common headers")
		}
		converted.values = unsafe.Slice(converted.native, normalHeaders)
	}
	index := 0
	for _, header := range headers {
		// Envoy pseudo headers are mapped to method/URI/status metadata and must
		// not be forwarded as ordinary libmodsecurity headers.
		if strings.HasPrefix(header.Name, ":") {
			continue
		}
		if header.Name == "" || strings.IndexByte(header.Name, 0) >= 0 {
			converted.free()
			return nil, fmt.Errorf("invalid Envoy header name")
		}
		name := C.CBytes([]byte(header.Name))
		converted.allocations = append(converted.allocations, name)
		var value unsafe.Pointer
		if len(header.Value) > 0 {
			value = C.CBytes(header.Value)
			converted.allocations = append(converted.allocations, value)
		}
		converted.values[index].name = (*C.char)(name)
		converted.values[index].name_size = C.size_t(len(header.Name))
		converted.values[index].value = (*C.char)(value)
		converted.values[index].value_size = C.size_t(len(header.Value))
		index++
	}
	return converted, nil
}

// requestHeadersForCommon restores Envoy's request authority as an ordinary
// Host header only when Envoy supplied no Host header. Envoy carries the
// authority in a pseudo header, while ModSecurity correctly evaluates Host as
// REQUEST_HEADERS:Host. The injected value must remain a valid bounded HTTP
// header value; ambiguous or control-character-bearing authority is rejected
// instead of becoming a new header-injection path.
func requestHeadersForCommon(headers []Header) ([]Header, error) {
	hasHost := false
	authorityCount := 0
	var authority []byte
	for _, header := range headers {
		if strings.EqualFold(header.Name, "host") {
			hasHost = true
			continue
		}
		if header.Name == ":authority" {
			authorityCount++
			authority = header.Value
		}
	}
	if hasHost || authorityCount == 0 {
		return headers, nil
	}
	if authorityCount != 1 {
		return nil, fmt.Errorf("ambiguous Envoy :authority header")
	}
	if !validAuthorityHeaderValue(authority) {
		return nil, fmt.Errorf("invalid Envoy :authority header")
	}
	withHost := make([]Header, 0, len(headers)+1)
	withHost = append(withHost, headers...)
	withHost = append(withHost, Header{Name: "Host", Value: authority})
	return withHost, nil
}

func validAuthorityHeaderValue(value []byte) bool {
	if len(value) == 0 {
		return false
	}
	for _, character := range value {
		if character < 0x21 || character > 0x7e {
			return false
		}
	}
	return true
}

func (headers *commonCHeaders) pointer() *C.msc_envoy_ext_proc_header {
	if headers == nil {
		return nil
	}
	return headers.native
}

func (headers *commonCHeaders) free() {
	if headers == nil {
		return
	}
	for _, allocation := range headers.allocations {
		C.free(allocation)
	}
	headers.allocations = nil
	if headers.native != nil {
		C.free(unsafe.Pointer(headers.native))
		headers.native = nil
	}
	headers.values = nil
}

type commonCRequest struct {
	value       *C.msc_envoy_ext_proc_request
	allocations []unsafe.Pointer
	headers     *commonCHeaders
}

func newCommonRequest(metadata StreamMetadata, headers []Header) (*commonCRequest, func(), error) {
	if err := validateCommonRequestMetadata(metadata.Request); err != nil {
		return nil, nil, err
	}
	requestHeaders, err := requestHeadersForCommon(headers)
	if err != nil {
		return nil, nil, err
	}
	convertedHeaders, err := newCommonCHeaders(requestHeaders)
	if err != nil {
		return nil, nil, err
	}
	request := &commonCRequest{headers: convertedHeaders}
	request.value = (*C.msc_envoy_ext_proc_request)(C.calloc(1, C.size_t(C.sizeof_msc_envoy_ext_proc_request)))
	if request.value == nil {
		convertedHeaders.free()
		return nil, nil, fmt.Errorf("allocate Common request")
	}
	allocate := func(value string) *C.char {
		allocation := C.CString(value)
		request.allocations = append(request.allocations, unsafe.Pointer(allocation))
		return allocation
	}
	request.value.method = allocate(metadata.Request.Method)
	request.value.uri = allocate(metadata.Request.URI)
	request.value.protocol = allocate(metadata.Request.Protocol)
	request.value.hostname = allocate(metadata.Request.Hostname)
	request.value.client_address = allocate(metadata.Request.ClientAddress)
	request.value.client_port = C.int(metadata.Request.ClientPort)
	request.value.server_address = allocate(metadata.Request.ServerAddress)
	request.value.server_port = C.int(metadata.Request.ServerPort)
	request.value.transaction_id = allocate(metadata.TransactionID)
	request.value.headers = convertedHeaders.pointer()
	request.value.header_count = C.size_t(len(convertedHeaders.values))
	return request, request.free, nil
}

func (request *commonCRequest) free() {
	if request == nil {
		return
	}
	for _, allocation := range request.allocations {
		C.free(allocation)
	}
	request.allocations = nil
	request.headers.free()
	if request.value != nil {
		C.free(unsafe.Pointer(request.value))
		request.value = nil
	}
}

type commonCResponse struct {
	value       *C.msc_envoy_ext_proc_response
	allocations []unsafe.Pointer
	headers     *commonCHeaders
}

func newCommonResponse(protocol string, headers []Header) (*commonCResponse, func(), error) {
	if strings.TrimSpace(protocol) == "" || strings.IndexByte(protocol, 0) >= 0 {
		return nil, nil, fmt.Errorf("missing Envoy request.protocol for Common response")
	}
	status, err := envoyResponseStatus(headers)
	if err != nil {
		return nil, nil, err
	}
	convertedHeaders, err := newCommonCHeaders(headers)
	if err != nil {
		return nil, nil, err
	}
	response := &commonCResponse{headers: convertedHeaders}
	response.value = (*C.msc_envoy_ext_proc_response)(C.calloc(1, C.size_t(C.sizeof_msc_envoy_ext_proc_response)))
	if response.value == nil {
		convertedHeaders.free()
		return nil, nil, fmt.Errorf("allocate Common response")
	}
	response.value.status = C.int(status)
	response.value.protocol = C.CString(protocol)
	response.allocations = append(response.allocations, unsafe.Pointer(response.value.protocol))
	response.value.headers = convertedHeaders.pointer()
	response.value.header_count = C.size_t(len(convertedHeaders.values))
	return response, response.free, nil
}

func (response *commonCResponse) free() {
	if response == nil {
		return
	}
	for _, allocation := range response.allocations {
		C.free(allocation)
	}
	response.allocations = nil
	response.headers.free()
	if response.value != nil {
		C.free(unsafe.Pointer(response.value))
		response.value = nil
	}
}

func validateCommonRequestMetadata(metadata RequestMetadata) error {
	for field, value := range map[string]string{
		"method":              metadata.Method,
		"URI":                 metadata.URI,
		"request.protocol":    metadata.Protocol,
		"source.address":      metadata.ClientAddress,
		"destination.address": metadata.ServerAddress,
	} {
		if strings.TrimSpace(value) == "" || strings.IndexByte(value, 0) >= 0 {
			return fmt.Errorf("missing or invalid Envoy %s required by Common runtime", field)
		}
	}
	if metadata.ClientPort < 0 || metadata.ClientPort > 65535 || metadata.ServerPort < 0 || metadata.ServerPort > 65535 {
		return fmt.Errorf("Envoy endpoint port is outside the valid range")
	}
	return nil
}

func envoyResponseStatus(headers []Header) (int, error) {
	for _, header := range headers {
		if header.Name != ":status" {
			continue
		}
		status, err := strconv.Atoi(string(header.Value))
		if err != nil || status < 100 || status > 599 {
			return 0, fmt.Errorf("invalid Envoy response :status")
		}
		return status, nil
	}
	return 0, fmt.Errorf("Envoy response headers are missing :status")
}

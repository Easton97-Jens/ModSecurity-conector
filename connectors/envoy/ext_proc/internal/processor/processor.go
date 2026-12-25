// SPDX-License-Identifier: Apache-2.0

package processor

import (
	"context"
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unicode"
	"unicode/utf8"

	corev3 "github.com/envoyproxy/go-control-plane/envoy/config/core/v3"
	extprocv3 "github.com/envoyproxy/go-control-plane/envoy/service/ext_proc/v3"
	typev3 "github.com/envoyproxy/go-control-plane/envoy/type/v3"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
	"google.golang.org/protobuf/types/known/structpb"
)

// Direction distinguishes request and response data while keeping the engine
// seam free from Envoy protobuf types.
type Direction string

const (
	DirectionRequest  Direction = "request"
	DirectionResponse Direction = "response"
)

// DefaultMaxActiveStreams is the process-wide cap for active ext_proc Process
// RPCs. gRPC's MaxConcurrentStreams setting applies per transport; this bound
// is deliberately enforced before a stream state or a Common transaction is
// allocated so multiple transports cannot multiply the service's live native
// transaction count.
const DefaultMaxActiveStreams = 128

// Header is a bounded, temporary view over one header. Values are never held
// in stream state. Engines must consume the value during the callback and must
// not retain it.
type Header struct {
	Name  string
	Value []byte
}

// RequestMetadata is the connection and pseudo-header metadata Envoy supplied
// for the downstream request. It deliberately contains no ordinary header or
// body payload. A Common/libmodsecurity bridge must reject missing required
// fields instead of substituting the Envoy-to-service gRPC peer address.
type RequestMetadata struct {
	Method        string
	URI           string
	Protocol      string
	Hostname      string
	ClientAddress string
	ClientPort    int
	ServerAddress string
	ServerPort    int
}

// StreamMetadata is deliberately small and contains no body/header payload.
type StreamMetadata struct {
	TransactionID string
	Request       RequestMetadata
}

// Summary is provided to the future Common/libmodsecurity adapter at cleanup.
// It records only counters and action metadata, never request or response body
// content.
type Summary struct {
	TransactionID             string
	RequestHeaderCount        uint64
	ResponseHeaderCount       uint64
	RequestBodyChunks         uint64
	RequestBodyNonemptyChunks uint64
	ResponseBodyChunks        uint64
	RequestBodyBytes          int64
	ResponseBodyBytes         int64
	LateAction                LateActionOutcome
	CloseReason               CloseReason
}

// Action is a prospective engine decision. A late strict decision requests
// Envoy's native local-reply path; native/wire observations establish whether
// the downstream headers were encoded and the affected stream was reset.
type Action string

const (
	ActionAllow    Action = "allow"
	ActionDeny     Action = "deny"
	ActionRedirect Action = "redirect"
)

// maxRedirectURLBytes matches the Common bridge's redirect_url[2049]
// storage (2048 bytes plus its terminating NUL). Keeping the bound here
// prevents a longer decision from reaching Envoy's location mutation even
// when a non-CGo test engine supplies the decision directly.
const maxRedirectURLBytes = 2048

// Decision is supplied by the connector-local evaluation seam. The production
// CGo build maps a real Common/libmodsecurity decision into this small form.
type Decision struct {
	Action Action
	Status int
	// RuleID is bounded Common rule metadata. It is emitted only as an
	// identifier in lifecycle evidence; request/response payloads never cross
	// this seam.
	RuleID      string
	RedirectURL string
}

func allowDecision() Decision {
	return Decision{Action: ActionAllow}
}

func (decision Decision) disruptive() bool {
	return decision.Action == ActionDeny || decision.Action == ActionRedirect
}

// LateActionOutcome records the processor message, never a downstream reset.
// A successfully sent late ImmediateResponse invokes Envoy's native local-reply
// path. Independent host/wire evidence must establish the downstream outcome.
type LateActionOutcome string

const (
	LateActionNone            LateActionOutcome = "none"
	LateActionLogged          LateActionOutcome = "log_only"
	LateActionStrictRequested LateActionOutcome = "strict_immediate_response_requested"
	LateActionStrictSent      LateActionOutcome = "strict_immediate_response_sent"
)

// CloseReason describes the ext_proc stream lifecycle, not a proven underlying
// HTTP reset cause. Envoy does not identify client versus upstream resets to
// this service on gRPC context cancellation alone.
type CloseReason string

const (
	CloseResponseEOS           CloseReason = "response_end_of_stream"
	CloseImmediateResponse     CloseReason = "request_immediate_response"
	CloseLateImmediateResponse CloseReason = "late_immediate_response"
	ClosePeerEOF               CloseReason = "grpc_peer_eof"
	CloseContextCanceled       CloseReason = "grpc_context_canceled_unattributed"
	CloseStreamIdleTimeout     CloseReason = "grpc_stream_idle_timeout"
	CloseStreamMaxLifetime     CloseReason = "grpc_stream_max_lifetime"
	CloseProcessorError        CloseReason = "processor_error"
)

// errStreamMaxLifetime distinguishes the connector-owned absolute lifetime
// from a deadline inherited from Envoy's parent/RPC context. context.Err()
// alone cannot make that distinction.
const (
	streamMaxLifetimeMessage      = "ext_proc stream maximum lifetime exceeded"
	engineOperationTimeoutMessage = "ext_proc engine operation timed out"
)

var errStreamMaxLifetime = errors.New(streamMaxLifetimeMessage)
var errEngineOperationTimeout = errors.New(engineOperationTimeoutMessage)

func streamMaxLifetimeExceeded(ctx context.Context) bool {
	return errors.Is(context.Cause(ctx), errStreamMaxLifetime)
}

// TransactionOpener receives only incremental data. The production
// libmodsecurity build installs CommonRuntimeEngine; PassthroughEngine remains
// for protobuf/unit development without CGo linkage.
type TransactionOpener interface {
	Open(context.Context, StreamMetadata) (Transaction, error)
}

// Transaction consumes each bounded header/body callback synchronously.
// Body slices are borrowed from the protobuf message and must not be retained.
type Transaction interface {
	ProcessHeaders(context.Context, Direction, []Header, bool) (Decision, error)
	ProcessBody(context.Context, Direction, []byte, bool) (Decision, error)
	Close(context.Context, Summary)
}

// ErrTransactionFinishPhaseSequence identifies a native incomplete lifecycle
// whose mandatory event was delivered and whose resources were safely freed.
// It remains a failed transaction completion without requiring a process restart.
var ErrTransactionFinishPhaseSequence = errors.New("transaction finish phase sequence")

// ErrTransactionFailed identifies a transaction that failed while it was
// processed, for example because its response exceeded the engine limit. Its
// terminal event was delivered and its native resources were freed, so other
// transactions are not affected.
var ErrTransactionFailed = errors.New("transaction failed")

// IsTransactionLocalFailure reports whether a cleanup failure concerns only the
// transaction that returned it. Every other cleanup failure requires a
// controlled restart.
func IsTransactionLocalFailure(err error) bool {
	return errors.Is(err, ErrTransactionFinishPhaseSequence) || errors.Is(err, ErrTransactionFailed)
}

// ErrCommonRuntimeTransactionCleanupTimeout means a transaction could not
// acquire its transaction gate during bounded cleanup. Continuing to
// serve with the transaction still registered would leak native state, so
// the connector must stop and let its supervisor restart it.
var ErrCommonRuntimeTransactionCleanupTimeout = errors.New("Common runtime transaction cleanup timed out; controlled process restart required")

// CleanupFailureReporter reports mandatory finish-event failures and unsafe
// native cleanup. IsTransactionLocalFailure identifies failures that are local
// to the transaction; sink failures and unsafe cleanup require controlled restart.
type CleanupFailureReporter interface {
	CleanupFailure() error
}

// ResponseCommitter is an optional transaction capability implemented by the
// Common/libmodsecurity bridge. It records the real adapter boundary only
// after ext_proc successfully sends a response-header CONTINUE to Envoy.
// Passthrough and test engines intentionally do not need to implement it.
type ResponseCommitter interface {
	MarkResponseCommitted(context.Context) error
}

// TransactionIDProvider is an optional capability for engines whose native
// transaction ID is resolved after the adapter opens its transaction.
type TransactionIDProvider interface {
	TransactionID() string
}

// AppliedAction records the host action that was actually accepted after a
// disruptive Common decision. It is deliberately separate from Decision:
// after a response commit the only truthful Envoy outcome is log-only, even
// if the rule engine requested a deny.
type AppliedAction string

const (
	AppliedActionDeny     AppliedAction = "deny"
	AppliedActionRedirect AppliedAction = "redirect"
	AppliedActionLogOnly  AppliedAction = "log_only"
)

// HostAction is payload-free confirmation that the ext_proc response was
// successfully written to Envoy. visible_status is the client-visible status
// that the adapter requested; it never stands in for an observed client byte.
type HostAction struct {
	Action          AppliedAction
	VisibleStatus   int
	TransportResult string
}

// HostActionRecorder is optional because the transport-only test engine has no
// native Common transaction. The real bridge records only successful actions,
// never a prospective decision or a failed gRPC send.
type HostActionRecorder interface {
	RecordHostAction(context.Context, HostAction) error
}

// Observer receives metadata-only stream completion records. It must never
// receive headers or body content: those values are intentionally borrowed by
// the stream adapter and are not retained in Summary.
type Observer interface {
	Record(Summary) error
}

type discardObserver struct{}

func (discardObserver) Record(Summary) error { return nil }

// PassthroughEngine is deliberately source-test-only. A binary built without
// the libmodsecurity tag refuses a Common runtime config rather than claiming
// that rule evaluation is wired.
type PassthroughEngine struct{}

func (PassthroughEngine) Open(context.Context, StreamMetadata) (Transaction, error) {
	return passthroughTransaction{}, nil
}

type passthroughTransaction struct{}

func (passthroughTransaction) ProcessHeaders(context.Context, Direction, []Header, bool) (Decision, error) {
	return allowDecision(), nil
}

func (passthroughTransaction) ProcessBody(context.Context, Direction, []byte, bool) (Decision, error) {
	return allowDecision(), nil
}

func (passthroughTransaction) Close(context.Context, Summary) {
	// The source-only passthrough engine owns no per-stream resources.
}

// Service implements Envoy's official ext_proc ExternalProcessor gRPC service.
type Service struct {
	extprocv3.UnimplementedExternalProcessorServer

	config   Config
	engine   TransactionOpener
	observer Observer
	active   sync.WaitGroup
	// admission is process-wide rather than connection-local. gRPC's stream
	// limit protects each HTTP/2 connection; this second gate also bounds
	// transaction state when a peer opens streams over many connections.
	admission chan struct{}
	// pendingReceives counts the one Recv goroutine owned by each active stream.
	// It is evidence for deterministic cleanup tests, not a second admission
	// control: the gRPC stream context remains the cancellation mechanism.
	pendingReceives atomic.Int64
	// fatalErrors receives the first terminal runtime failure. It is buffered so
	// an RPC cleanup or post-send evidence path never blocks while main stops
	// the gRPC server for a controlled supervisor restart. The channel is
	// deliberately never closed.
	fatalErrors chan error
	fatalOnce   sync.Once
	fatalMu     sync.RWMutex
	fatalErr    error
}

func NewService(config Config, engine TransactionOpener) (*Service, error) {
	return NewServiceWithObserver(config, engine, discardObserver{})
}

// NewServiceWithObserver constructs a service with an optional completion
// observer. A nil observer is equivalent to a discard observer, which keeps
// the existing unit-test and library API safe for callers that do not need
// runtime evidence.
func NewServiceWithObserver(config Config, engine TransactionOpener, observer Observer) (*Service, error) {
	return newServiceWithStreamLimit(config, engine, observer, DefaultMaxActiveStreams)
}

// newServiceWithStreamLimit is intentionally package-private: the shipped
// runtime has one safe aggregate limit, while tests can exercise admission and
// release with a small deterministic capacity.
func newServiceWithStreamLimit(config Config, engine TransactionOpener, observer Observer, streamLimit int) (*Service, error) {
	if err := config.Validate(); err != nil {
		return nil, err
	}
	if engine == nil {
		return nil, fmt.Errorf("ext_proc engine is required")
	}
	if streamLimit <= 0 {
		return nil, fmt.Errorf("ext_proc active stream limit must be positive")
	}
	// Keep the test seam (and any future transport-specific limit) from
	// widening the operator-configured process-wide bound. The effective
	// admission capacity is the stricter of the two limits.
	if streamLimit < config.MaxConcurrentStreams {
		config.MaxConcurrentStreams = streamLimit
	}
	if err := validateLateActionPolicyAdmission(config.LateActionPolicy, engine); err != nil {
		return nil, err
	}
	if observer == nil {
		observer = discardObserver{}
	}
	return &Service{
		config:      config,
		engine:      engine,
		observer:    observer,
		admission:   make(chan struct{}, config.MaxConcurrentStreams),
		fatalErrors: make(chan error, 1),
	}, nil
}

// FatalErrors reports the first terminal failure that makes in-process reuse
// unsafe. Its receipt is consumed by the process owner; stream handlers only
// return a bounded gRPC failure and never call os.Exit.
func (service *Service) FatalErrors() <-chan error {
	if service == nil {
		return nil
	}
	return service.fatalErrors
}

func (service *Service) terminalFailure() error {
	if service == nil {
		return nil
	}
	service.fatalMu.RLock()
	defer service.fatalMu.RUnlock()
	return service.fatalErr
}

func (service *Service) reportFatal(err error) {
	if service == nil || err == nil {
		return
	}
	service.fatalOnce.Do(func() {
		service.fatalMu.Lock()
		service.fatalErr = err
		service.fatalMu.Unlock()
		service.fatalErrors <- err
	})
}

// acquireStreamAdmission couples the terminal-state check to the admission
// reservation. reportFatal cannot publish a fatal state while the read lock is
// held, so a reservation is ordered either before that publication (and is
// released by the caller) or rejected after it. The second check closes the
// interval between releasing the lock and beginning stream setup without
// turning a fatal state into a usable transaction.
func (service *Service) acquireStreamAdmission() error {
	service.fatalMu.RLock()
	if service.fatalErr != nil {
		service.fatalMu.RUnlock()
		return status.Error(codes.Unavailable, "ext_proc connector is restarting after a terminal cleanup failure")
	}
	select {
	case service.admission <- struct{}{}:
		service.fatalMu.RUnlock()
		if service.terminalFailure() != nil {
			<-service.admission
			return status.Error(codes.Unavailable, "ext_proc connector is restarting after a terminal cleanup failure")
		}
		return nil
	default:
		service.fatalMu.RUnlock()
		return status.Error(codes.ResourceExhausted, "ext_proc concurrent stream limit reached")
	}
}

// Process owns one Envoy ext_proc gRPC stream and therefore one independent
// transaction state. No state is shared across parallel streams.
func (service *Service) Process(stream extprocv3.ExternalProcessor_ProcessServer) (processErr error) {
	if err := service.acquireStreamAdmission(); err != nil {
		// Reject before allocating stream state or opening a Common
		// transaction. This makes overload and terminal restart a clean gRPC
		// admission failure and leaves no transaction/WaitGroup state to clean
		// up.
		return err
	}
	defer func() { <-service.admission }()
	service.active.Add(1)
	defer service.active.Done()

	state := newStreamState(service.config, service.engine, service.observer)
	streamContext, cancel := context.WithTimeoutCause(stream.Context(), service.config.streamMaxLifetime(), errStreamMaxLifetime)
	defer cancel()
	closeReason := ClosePeerEOF
	defer func() {
		// A watchdog-abandoned native handler still owns every mutable stream
		// field. Its deferred reaper closes the transaction after the handler
		// returns, so this goroutine must not inspect or mutate state meanwhile.
		if state.deferredCleanup.Load() {
			return
		}
		if err := state.close(closeReason); state.cleanupFailure != nil {
			// A native cleanup timeout is terminal even when the active stream
			// already failed for another reason. Do not let that earlier gRPC
			// status hide the fact that continued process reuse is unsafe.
			service.reportFatal(state.cleanupFailure)
			if processErr == nil {
				processErr = status.Errorf(codes.Internal, "ext_proc metadata evidence: %v", err)
			}
		} else if err != nil && processErr == nil {
			processErr = status.Errorf(codes.Internal, "ext_proc metadata evidence: %v", err)
		}
	}()
	return service.processStream(stream, streamContext, state, &closeReason)
}

func (service *Service) processStream(stream extprocv3.ExternalProcessor_ProcessServer, ctx context.Context, state *streamState, closeReason *CloseReason) error {
	for {
		request, receivedCloseReason, done, err := receiveProcessingRequest(
			stream, ctx, service.config.streamIdleTimeout(), &service.pendingReceives)
		if err != nil {
			*closeReason = receivedCloseReason
			return err
		}
		if done {
			*closeReason = receivedCloseReason
			if state.responseHeadersSeen && !state.responseDone && !state.immediateResponse {
				return status.Error(codes.Unavailable, "ext_proc response stream ended before EOS")
			}
			return nil
		}
		terminal, requestCloseReason, err := service.processRequest(ctx, stream, state, request)
		if err != nil {
			*closeReason = requestCloseReason
			return err
		}
		if terminal {
			*closeReason = requestCloseReason
			return nil
		}
	}
}

type processingReceiveResult struct {
	request *extprocv3.ProcessingRequest
	err     error
}

// receiveProcessingRequest bounds inactivity, not evaluation. Activity means
// one complete ProcessingRequest arrived from Envoy; after every arrival the
// next interval begins only after the response/engine work for that message
// has completed. The gRPC server cancels stream.Context when Process returns,
// so the single buffered receive result cannot strand a sender after an idle
// deadline or a server shutdown.
func receiveProcessingRequest(
	stream extprocv3.ExternalProcessor_ProcessServer,
	ctx context.Context,
	idleTimeout time.Duration,
	pendingReceives *atomic.Int64,
) (*extprocv3.ProcessingRequest, CloseReason, bool, error) {
	resultChannel := make(chan processingReceiveResult, 1)
	if pendingReceives != nil {
		pendingReceives.Add(1)
	}
	go func() {
		if pendingReceives != nil {
			defer pendingReceives.Add(-1)
		}
		request, err := stream.Recv()
		resultChannel <- processingReceiveResult{request: request, err: err}
	}()

	timer := time.NewTimer(idleTimeout)
	defer timer.Stop()
	select {
	case result := <-resultChannel:
		if err := ctx.Err(); err != nil {
			if streamMaxLifetimeExceeded(ctx) {
				return nil, CloseStreamMaxLifetime, false,
					status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
			}
			return nil, CloseContextCanceled, true, nil
		}
		return classifyProcessingReceiveResult(stream, result.request, result.err)
	case <-ctx.Done():
		if streamMaxLifetimeExceeded(ctx) {
			return nil, CloseStreamMaxLifetime, false,
				status.Errorf(codes.DeadlineExceeded,
					streamMaxLifetimeMessage)
		}
		return nil, CloseContextCanceled, true, nil
	case <-timer.C:
		return nil, CloseStreamIdleTimeout, false,
			status.Errorf(codes.DeadlineExceeded,
				"ext_proc stream idle timeout after %s", idleTimeout)
	}
}

func classifyProcessingReceiveResult(
	stream extprocv3.ExternalProcessor_ProcessServer,
	request *extprocv3.ProcessingRequest,
	err error,
) (*extprocv3.ProcessingRequest, CloseReason, bool, error) {
	if err == nil {
		return request, ClosePeerEOF, false, nil
	}
	if errors.Is(err, io.EOF) {
		return nil, ClosePeerEOF, true, nil
	}
	if stream.Context().Err() != nil {
		return nil, CloseContextCanceled, true, nil
	}
	return nil, CloseProcessorError, false, status.Errorf(codes.Unknown, "ext_proc receive failed: %v", err)
}

func (service *Service) processRequest(ctx context.Context, stream extprocv3.ExternalProcessor_ProcessServer, state *streamState, request *extprocv3.ProcessingRequest) (bool, CloseReason, error) {
	if err := ctx.Err(); err != nil {
		return streamCancellationResult(ctx)
	}
	response, terminal, err := service.handleWithWatchdog(ctx, state, request)
	if err != nil {
		return service.processRequestError(ctx, err)
	}
	if request.GetObservabilityMode() {
		return false, ClosePeerEOF, nil
	}
	if err := ctx.Err(); err != nil {
		return streamCancellationResult(ctx)
	}
	closeReason, sent, sendErr := service.sendProcessingResponse(ctx, stream, response)
	if sent {
		if err := service.recordSuccessfulResponseEvidenceWithWatchdog(ctx, state, request, response); err != nil {
			return service.responseEvidenceFailure(closeReason, err)
		}
	}
	if sendErr != nil {
		return false, closeReason, sendErr
	}
	if !sent {
		return true, closeReason, nil
	}
	if terminal {
		return true, state.completionReason(), nil
	}
	return false, ClosePeerEOF, nil
}

func streamCancellationResult(ctx context.Context) (bool, CloseReason, error) {
	if streamMaxLifetimeExceeded(ctx) {
		return false, CloseStreamMaxLifetime, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
	}
	return true, CloseContextCanceled, nil
}

func (service *Service) processRequestError(ctx context.Context, err error) (bool, CloseReason, error) {
	if streamMaxLifetimeExceeded(ctx) {
		return false, CloseStreamMaxLifetime, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
	}
	if errors.Is(err, context.Canceled) {
		if ctx.Err() != nil {
			return true, CloseContextCanceled, nil
		}
		return false, CloseProcessorError,
			status.Errorf(codes.Canceled, "ext_proc engine operation canceled: %v", err)
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return false, CloseProcessorError,
			status.Errorf(codes.DeadlineExceeded, "ext_proc engine operation timed out: %v", err)
	}
	return false, CloseProcessorError, status.Errorf(codes.InvalidArgument, "ext_proc request rejected: %v", err)
}

func (service *Service) responseEvidenceFailure(closeReason CloseReason, err error) (bool, CloseReason, error) {
	service.reportFatal(fmt.Errorf("ext_proc successful response evidence failed; controlled restart required: %w", err))
	if closeReason != CloseStreamMaxLifetime {
		closeReason = CloseProcessorError
	}
	return false, closeReason, status.Errorf(codes.Internal, "ext_proc successful response evidence failed: %v", err)
}

// recordSuccessfulResponseEvidenceWithWatchdog keeps the stream handler
// bounded even when a native evidence call has already entered CGo and ignores
// its context. The stream state is handed to the same single reaper used for
// a stuck engine handler; Process must not close or inspect it concurrently.
func (service *Service) recordSuccessfulResponseEvidenceWithWatchdog(ctx context.Context, state *streamState, request *extprocv3.ProcessingRequest, response *extprocv3.ProcessingResponse) error {
	resultChannel := make(chan error, 1)
	evidenceDone := make(chan struct{})
	go func() {
		defer close(evidenceDone)
		resultChannel <- state.recordSuccessfulResponseEvidence(ctx, request, response)
	}()
	timer := time.NewTimer(service.config.cleanupTimeout())
	defer timer.Stop()
	select {
	case err := <-resultChannel:
		return err
	case <-timer.C:
		stuckErr := fmt.Errorf("ext_proc response evidence remained blocked after bounded cleanup grace; controlled restart required")
		reason := CloseProcessorError
		if streamMaxLifetimeExceeded(ctx) {
			reason = CloseStreamMaxLifetime
		}
		state.deferCleanupUntilOperationReturns(service, evidenceDone, reason)
		service.reportFatal(stuckErr)
		return stuckErr
	}
}

type streamHandleResult struct {
	response *extprocv3.ProcessingResponse
	terminal bool
	err      error
}

// handleWithWatchdog keeps the stream handler responsive when a native engine
// call ignores context cancellation. Native calls cannot be force-interrupted
// safely, so a stuck call is allowed a bounded cleanup grace period. If it
// still does not return, the process owner is notified to stop/restart the
// server. Cleanup ownership transfers to a reaper that waits for the handler
// to return, so no goroutine concurrently accesses the native transaction or
// mutable stream state.
func (service *Service) handleWithWatchdog(ctx context.Context, state *streamState, request *extprocv3.ProcessingRequest) (*extprocv3.ProcessingResponse, bool, error) {
	operationContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
	defer cancel()
	resultChannel := make(chan streamHandleResult, 1)
	handlerDone := make(chan struct{})
	go func() {
		defer close(handlerDone)
		response, terminal, err := state.handle(operationContext, request)
		resultChannel <- streamHandleResult{response: response, terminal: terminal, err: err}
	}()
	select {
	case result := <-resultChannel:
		// A result racing with cancellation is not a successful operation. The
		// handler may have mutated native state after its deadline, so never
		// let a late allow/deny result reach Envoy or response-evidence paths.
		if context.Cause(operationContext) != nil {
			if streamMaxLifetimeExceeded(ctx) {
				return nil, false, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
			}
			if ctx.Err() != nil {
				return nil, true, nil
			}
			return nil, false, status.Error(codes.DeadlineExceeded, engineOperationTimeoutMessage)
		}
		return result.response, result.terminal, result.err
	case <-operationContext.Done():
		graceTimer := time.NewTimer(service.config.cleanupTimeout())
		defer graceTimer.Stop()
		select {
		case <-resultChannel:
			if streamMaxLifetimeExceeded(ctx) {
				return nil, false, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
			}
			if ctx.Err() != nil {
				return nil, true, nil
			}
			return nil, false, status.Error(codes.DeadlineExceeded, engineOperationTimeoutMessage)
		case <-graceTimer.C:
			stuckErr := fmt.Errorf("ext_proc native handler remained blocked after stream cancellation; controlled restart required")
			closeReason := CloseProcessorError
			if streamMaxLifetimeExceeded(ctx) {
				closeReason = CloseStreamMaxLifetime
			}
			state.deferCleanupUntilOperationReturns(service, handlerDone, closeReason)
			if streamMaxLifetimeExceeded(ctx) {
				service.reportFatal(stuckErr)
				return nil, false, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
			}
			if ctx.Err() != nil {
				service.reportFatal(stuckErr)
				return nil, true, nil
			}
			service.reportFatal(stuckErr)
			return nil, false, status.Error(codes.DeadlineExceeded, engineOperationTimeoutMessage)
		}
	}
}

// deferCleanupUntilOperationReturns transfers state ownership from Process to
// a single reaper. A native call may ignore cancellation, so calling Close
// while that operation still mutates state would race and can free a live
// transaction. The controlled restart is already terminal; if the call later
// returns before process exit, the reaper still releases the transaction once.
func (state *streamState) deferCleanupUntilOperationReturns(service *Service, operationDone <-chan struct{}, reason CloseReason) {
	if !state.deferredCleanup.CompareAndSwap(false, true) {
		return
	}
	go func() {
		<-operationDone
		if err := state.closeOwned(reason); state.cleanupFailure != nil {
			service.reportFatal(fmt.Errorf("ext_proc deferred native operation cleanup failed: %w", err))
		}
	}()
}

// sendProcessingResponse cannot pass a derived deadline to gRPC's server
// stream Send method. When the derived stream context ends, it gives a Send
// already in flight one bounded cleanup grace to report its result. A known
// success is an irreversible Envoy boundary and is returned as sent so its
// Common response-commit/host-action evidence can be recorded. A late or
// unreturned Send still reports the existing terminal controlled-restart
// condition; the grace is cleanup, not an extension of stream lifetime.
func (service *Service) sendProcessingResponse(ctx context.Context, stream extprocv3.ExternalProcessor_ProcessServer, response *extprocv3.ProcessingResponse) (CloseReason, bool, error) {
	resultChannel := make(chan error, 1)
	go func() {
		resultChannel <- stream.Send(response)
	}()
	select {
	case err := <-resultChannel:
		return service.classifyProcessingResponseSend(ctx, stream, err)
	case <-ctx.Done():
		graceTimer := time.NewTimer(service.config.cleanupTimeout())
		defer graceTimer.Stop()
		select {
		case err := <-resultChannel:
			return service.classifyProcessingResponseSend(ctx, stream, err)
		case <-graceTimer.C:
			service.reportFatal(fmt.Errorf("ext_proc response send exceeded bounded cleanup grace after stream cancellation; controlled restart required"))
			return service.responseSendContextFailure(ctx, false)
		}
	}
}

func (service *Service) classifyProcessingResponseSend(ctx context.Context, stream extprocv3.ExternalProcessor_ProcessServer, err error) (CloseReason, bool, error) {
	if err == nil {
		if ctx.Err() != nil {
			return service.responseSendContextFailure(ctx, true)
		}
		return ClosePeerEOF, true, nil
	}
	if ctx.Err() != nil {
		return service.responseSendContextFailure(ctx, false)
	}
	if stream.Context().Err() != nil {
		return CloseContextCanceled, false, nil
	}
	return CloseProcessorError, false, status.Errorf(codes.Unavailable, "ext_proc response send failed: %v", err)
}

func (service *Service) responseSendContextFailure(ctx context.Context, sent bool) (CloseReason, bool, error) {
	if streamMaxLifetimeExceeded(ctx) {
		service.reportFatal(fmt.Errorf("ext_proc response send exceeded stream maximum lifetime; controlled restart required"))
		return CloseStreamMaxLifetime, sent, status.Error(codes.DeadlineExceeded, streamMaxLifetimeMessage)
	}
	return CloseContextCanceled, sent, nil
}

type streamState struct {
	config   Config
	engine   TransactionOpener
	observer Observer

	transaction   Transaction
	transactionID string
	request       RequestMetadata

	requestHeadersSeen  bool
	responseHeadersSeen bool
	requestDone         bool
	responseDone        bool
	responseStatus      int
	// responseHeadersSeen means Envoy delivered upstream response headers to
	// this service. It is an ordering boundary, not proof that Envoy released
	// anything downstream. responseCommitted changes only after this service
	// successfully sends the matching CONTINUE response to Envoy. It still does
	// not claim that a client byte has been observed.
	responseCommitted bool
	immediateResponse bool
	closed            bool
	deferredCleanup   atomic.Bool
	pendingHostAction *HostAction
	cleanupFailure    error

	summary Summary
}

func newStreamState(config Config, engine TransactionOpener, observer Observer) *streamState {
	return &streamState{config: config, engine: engine, observer: observer, summary: Summary{LateAction: LateActionNone}}
}

func (state *streamState) handle(ctx context.Context, request *extprocv3.ProcessingRequest) (*extprocv3.ProcessingResponse, bool, error) {
	if request == nil || request.GetRequest() == nil {
		return nil, false, fmt.Errorf("empty processing request")
	}
	switch message := request.GetRequest().(type) {
	case *extprocv3.ProcessingRequest_RequestHeaders:
		return state.handleHeaders(ctx, DirectionRequest, message.RequestHeaders, request.GetAttributes())
	case *extprocv3.ProcessingRequest_ResponseHeaders:
		return state.handleHeaders(ctx, DirectionResponse, message.ResponseHeaders, nil)
	case *extprocv3.ProcessingRequest_RequestBody:
		return state.handleBody(ctx, DirectionRequest, message.RequestBody)
	case *extprocv3.ProcessingRequest_ResponseBody:
		return state.handleBody(ctx, DirectionResponse, message.ResponseBody)
	case *extprocv3.ProcessingRequest_RequestTrailers:
		return state.handleTrailers(ctx, DirectionRequest, message.RequestTrailers)
	case *extprocv3.ProcessingRequest_ResponseTrailers:
		return state.handleTrailers(ctx, DirectionResponse, message.ResponseTrailers)
	default:
		return nil, false, fmt.Errorf("unsupported processing request type %T", message)
	}
}

func (state *streamState) handleHeaders(ctx context.Context, direction Direction, message *extprocv3.HttpHeaders, attributes map[string]*structpb.Struct) (*extprocv3.ProcessingResponse, bool, error) {
	if message == nil {
		return nil, false, fmt.Errorf("%s headers are missing", direction)
	}
	if err := state.recordHeaderArrival(direction); err != nil {
		return nil, false, err
	}
	headers, transactionID, limitDecision, err := state.decodeHeaders(message.GetHeaders())
	if err != nil {
		return nil, false, err
	}
	if err := state.recordRequestHeaders(direction, headers, transactionID, attributes); err != nil {
		return nil, false, err
	}
	if err := state.ensureTransaction(ctx); err != nil {
		return nil, false, err
	}

	decision := limitDecision
	if decision.Action == ActionAllow {
		decision, err = state.processHeaders(ctx, direction, headers, message.GetEndOfStream())
		if err != nil {
			return nil, false, err
		}
	}
	state.recordHeaderProgress(direction, headers, message.GetEndOfStream())
	response, final, err := state.responseForDecision(headerPhase(direction), decision, state.responseDone)
	if limitDecision.Action != ActionAllow {
		// The adapter took this decision, so the engine has no pending decision
		// that a host action could confirm.
		state.pendingHostAction = nil
	}
	return response, final, err
}

func (state *streamState) recordHeaderArrival(direction Direction) error {
	if direction == DirectionRequest {
		if state.requestHeadersSeen {
			return fmt.Errorf("duplicate request headers")
		}
		state.requestHeadersSeen = true
		return nil
	}
	if !state.requestHeadersSeen {
		return fmt.Errorf("response headers arrived before request headers")
	}
	if state.responseHeadersSeen {
		return fmt.Errorf("duplicate response headers")
	}
	// The arrival of upstream response headers is only an ordering boundary.
	// A response becomes committed for this adapter only after Process sends
	// the matching CONTINUE response successfully.
	state.responseHeadersSeen = true
	return nil
}

func (state *streamState) recordRequestHeaders(direction Direction, headers []Header, transactionID string, attributes map[string]*structpb.Struct) error {
	if direction != DirectionRequest {
		return nil
	}
	if transactionID != "" {
		state.transactionID = transactionID
	}
	metadata, err := requestMetadataFromEnvoy(headers, attributes)
	if err != nil {
		return err
	}
	state.request = metadata
	return nil
}

func (state *streamState) recordHeaderProgress(direction Direction, headers []Header, endOfStream bool) {
	if direction == DirectionRequest {
		state.summary.RequestHeaderCount += uint64(len(headers))
		state.requestDone = endOfStream
		return
	}
	state.responseStatus = responseStatusFromHeaders(headers)
	state.summary.ResponseHeaderCount += uint64(len(headers))
	state.responseDone = endOfStream
}

func (state *streamState) handleBody(ctx context.Context, direction Direction, message *extprocv3.HttpBody) (*extprocv3.ProcessingResponse, bool, error) {
	if message == nil {
		return nil, false, fmt.Errorf("%s body is missing", direction)
	}
	if err := state.validateBodyOrder(direction); err != nil {
		return nil, false, err
	}
	if err := state.ensureTransaction(ctx); err != nil {
		return nil, false, err
	}

	body := message.GetBody()
	decision := state.bodyLimitDecision(direction, len(body))
	if decision.Action == ActionDeny && decision.Status == 500 {
		return nil, false, fmt.Errorf("body chunk exceeds technical capacity or accounting overflow")
	}
	if decision.Action == ActionAllow {
		processedDecision, err := state.processBody(ctx, direction, body, message.GetEndOfStream())
		if err != nil {
			return nil, false, err
		}
		decision = processedDecision
	}

	state.recordBodyProgress(direction, len(body), message.GetEndOfStream())
	return state.responseForDecision(bodyPhase(direction), decision, state.responseDone)
}

func (state *streamState) validateBodyOrder(direction Direction) error {
	if direction == DirectionRequest {
		if !state.requestHeadersSeen || state.requestDone {
			return fmt.Errorf("request body violates stream order")
		}
		return nil
	}
	if !state.responseHeadersSeen || state.responseDone {
		return fmt.Errorf("response body violates stream order")
	}
	return nil
}

func (state *streamState) bodyLimitDecision(direction Direction, bodyLength int) Decision {
	if bodyLength < 0 || bodyLength > state.config.MaxBodyChunkBytes {
		return Decision{Action: ActionDeny, Status: 500}
	}
	if direction == DirectionResponse {
		if state.summary.ResponseBodyBytes < 0 {
			return Decision{Action: ActionDeny, Status: 500}
		}
		return allowDecision()
	}
	current := state.summary.RequestBodyBytes
	chunks := state.summary.RequestBodyChunks
	if chunks == math.MaxUint64 {
		return Decision{Action: ActionDeny, Status: 500}
	}
	_, ok := cumulativeBodyBytes(current, bodyLength)
	if !ok {
		return Decision{Action: ActionDeny, Status: 500}
	}

	return allowDecision()
}

// cumulativeBodyBytes validates the conversion from the protobuf body length
// to the signed counter type before adding it. A body length is normally a
// non-negative int from len, but keeping that assumption at this boundary
// prevents a malformed or future caller from turning the counter negative.
func cumulativeBodyBytes(current int64, bodyLength int) (int64, bool) {
	if current < 0 || bodyLength < 0 {
		return 0, false
	}
	increment := int64(bodyLength)
	if increment < 0 || current > math.MaxInt64-increment {
		return 0, false
	}
	return current + increment, true
}

func (state *streamState) recordBodyProgress(direction Direction, bodyLength int, endOfStream bool) {
	if direction == DirectionRequest {
		next, ok := cumulativeBodyBytes(state.summary.RequestBodyBytes, bodyLength)
		if !ok {
			return
		}
		state.summary.RequestBodyChunks++
		if bodyLength > 0 {
			state.summary.RequestBodyNonemptyChunks++
		}
		state.summary.RequestBodyBytes = next
		state.requestDone = endOfStream
		return
	}
	if state.summary.ResponseBodyBytes < 0 || bodyLength < 0 {
		return
	}
	next, ok := cumulativeBodyBytes(state.summary.ResponseBodyBytes, bodyLength)
	if !ok {
		next = math.MaxInt64
	}
	// Response observations must not impose a cumulative delivery limit.
	if state.summary.ResponseBodyChunks < math.MaxUint64 {
		state.summary.ResponseBodyChunks++
	}
	state.summary.ResponseBodyBytes = next
	state.responseDone = endOfStream
}

func (state *streamState) handleTrailers(ctx context.Context, direction Direction, message *extprocv3.HttpTrailers) (*extprocv3.ProcessingResponse, bool, error) {
	if message == nil {
		return nil, false, fmt.Errorf("%s trailers are missing", direction)
	}
	if direction == DirectionRequest {
		if !state.requestHeadersSeen || state.requestDone {
			return nil, false, fmt.Errorf("request trailers violate stream order")
		}
	} else if !state.responseHeadersSeen || state.responseDone {
		return nil, false, fmt.Errorf("response trailers violate stream order")
	}
	if err := state.ensureTransaction(ctx); err != nil {
		return nil, false, err
	}
	// Trailers are the body end-of-stream signal when the preceding streamed
	// body chunks did not carry end_of_stream. The Common runtime has no
	// separate trailer API, so finish the corresponding incremental body
	// lifecycle with an empty final chunk. Trailer fields themselves are never
	// retained or converted into synthetic body content.
	decision, err := state.processBody(ctx, direction, nil, true)
	if err != nil {
		return nil, false, err
	}
	if direction == DirectionRequest {
		state.requestDone = true
	} else {
		state.responseDone = true
	}
	return state.responseForDecision(trailerPhase(direction), decision, state.responseDone)
}

func (state *streamState) ensureTransaction(ctx context.Context) error {
	if state.transaction != nil {
		return nil
	}
	engineContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
	defer cancel()
	transaction, err := state.engine.Open(engineContext, StreamMetadata{
		TransactionID: state.transactionID,
		Request:       state.request,
	})
	if err != nil {
		return fmt.Errorf("open transaction: %w", err)
	}
	if transaction == nil {
		return fmt.Errorf("open transaction returned nil")
	}
	state.transaction = transaction
	return nil
}

func (state *streamState) processHeaders(ctx context.Context, direction Direction, headers []Header, eos bool) (Decision, error) {
	engineContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
	defer cancel()
	decision, err := state.transaction.ProcessHeaders(engineContext, direction, headers, eos)
	if err != nil {
		return Decision{}, fmt.Errorf("process %s headers: %w", direction, err)
	}
	if provider, ok := state.transaction.(TransactionIDProvider); ok {
		if transactionID := provider.TransactionID(); transactionID != "" {
			state.transactionID = transactionID
		}
	}
	return normalizeDecision(decision), nil
}

func (state *streamState) processBody(ctx context.Context, direction Direction, body []byte, eos bool) (Decision, error) {
	engineContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
	defer cancel()
	decision, err := state.transaction.ProcessBody(engineContext, direction, body, eos)
	if err != nil {
		return Decision{}, fmt.Errorf("process %s body: %w", direction, err)
	}
	return normalizeDecision(decision), nil
}

func (state *streamState) decodeHeaders(headerMap *corev3.HeaderMap) ([]Header, string, Decision, error) {
	if headerMap == nil {
		return nil, "", requestHeadersTooLargeDecision(), nil
	}
	values := headerMap.GetHeaders()
	if len(values) > state.config.MaxHeaderCount {
		return nil, "", requestHeadersTooLargeDecision(), nil
	}
	return state.decodeHeaderValues(values)
}

func requestHeadersTooLargeDecision() Decision {
	return Decision{Action: ActionDeny, Status: int(typev3.StatusCode_RequestHeaderFieldsTooLarge)}
}

func (state *streamState) decodeHeaderValues(values []*corev3.HeaderValue) ([]Header, string, Decision, error) {
	headers := make([]Header, 0, len(values))
	total := 0
	transactionID := ""
	for _, value := range values {
		header, updatedTotal, updatedTransactionID, decision, err := state.decodeHeader(value, total, transactionID)
		if err != nil {
			return nil, "", Decision{}, err
		}
		if decision.Action != ActionAllow {
			return nil, "", decision, nil
		}
		total = updatedTotal
		transactionID = updatedTransactionID
		headers = append(headers, header)
	}
	return headers, transactionID, allowDecision(), nil
}

func (state *streamState) decodeHeader(value *corev3.HeaderValue, total int, transactionID string) (Header, int, string, Decision, error) {
	if value == nil {
		return Header{}, 0, "", Decision{}, fmt.Errorf("nil header")
	}
	name := value.GetKey()
	body := headerValueBytes(value)
	if len(name) > state.config.MaxHeaderNameBytes || len(body) > state.config.MaxHeaderValueBytes {
		return Header{}, 0, "", requestHeadersTooLargeDecision(), nil
	}
	if !validEnvoyHeaderName(name) {
		return Header{}, 0, "", Decision{}, fmt.Errorf("invalid Envoy header name")
	}
	if !validEnvoyHeaderValue(body) {
		return Header{}, 0, "", Decision{}, fmt.Errorf("invalid Envoy header value for %s", name)
	}
	if total > state.config.MaxTotalHeaderBytes || len(name) > state.config.MaxTotalHeaderBytes-total {
		return Header{}, 0, "", requestHeadersTooLargeDecision(), nil
	}
	updatedTotal := total + len(name)
	if len(body) > state.config.MaxTotalHeaderBytes-updatedTotal {
		return Header{}, 0, "", requestHeadersTooLargeDecision(), nil
	}
	updatedTotal += len(body)
	if transactionID == "" && strings.EqualFold(name, state.config.TransactionIDHeader) {
		transactionID = boundedTransactionID(body)
	}
	return Header{Name: name, Value: body}, updatedTotal, transactionID, allowDecision(), nil
}

// validEnvoyHeaderName accepts ordinary HTTP token names and Envoy's pseudo
// headers (a single leading colon followed by a token). Header names are
// deliberately ASCII-only; accepting arbitrary UTF-8 here would create a
// different name grammar at the CGo boundary.
func validEnvoyHeaderName(name string) bool {
	if name == "" {
		return false
	}
	start := 0
	if name[0] == ':' {
		start = 1
	}
	if start == len(name) {
		return false
	}
	for i := start; i < len(name); i++ {
		if !isHTTPTokenByte(name[i]) {
			return false
		}
	}
	return true
}

func isHTTPTokenByte(value byte) bool {
	if value >= 'a' && value <= 'z' || value >= 'A' && value <= 'Z' || value >= '0' && value <= '9' {
		return true
	}
	switch value {
	case '!', '#', '$', '%', '&', '\'', '*', '+', '-', '.', '^', '_', '`', '|', '~':
		return true
	default:
		return false
	}
}

// validEnvoyHeaderValue is the last validation before request/response
// headers can reach the Common CGo bridge. HTAB remains valid horizontal
// whitespace; all other C0 controls, DEL, CR/LF, and malformed UTF-8 fail
// closed so raw header sinks cannot receive a split or binary value.
func validEnvoyHeaderValue(value []byte) bool {
	if !utf8.Valid(value) {
		return false
	}
	for _, character := range value {
		if character == '\t' {
			continue
		}
		if character < 0x20 || character == 0x7f {
			return false
		}
	}
	return true
}

func headerValueBytes(value *corev3.HeaderValue) []byte {
	if raw := value.GetRawValue(); raw != nil {
		return raw
	}
	// Envoy's string field is UTF-8. This bounded conversion is necessary only
	// when raw_value was not used; stream state still never retains it.
	return []byte(value.GetValue())
}

func boundedTransactionID(value []byte) string {
	const maximumTransactionIDBytes = 128
	if len(value) == 0 || len(value) > maximumTransactionIDBytes {
		return ""
	}
	for _, byteValue := range value {
		if byteValue < 0x21 || byteValue > 0x7e {
			return ""
		}
	}
	return string(value)
}

func responseStatusFromHeaders(headers []Header) int {
	for _, header := range headers {
		if header.Name != ":status" {
			continue
		}
		status, err := strconv.Atoi(string(header.Value))
		if err == nil && status >= 100 && status <= 599 {
			return status
		}
		return 0
	}
	return 0
}

// requestMetadataFromEnvoy maps only Envoy-provided pseudo headers and the
// explicit request_attributes requested in the checked-in filter config. It
// requires an authority or Host header, while optional transport metadata may
// remain absent for a transport-only engine. It never silently substitutes the
// gRPC peer endpoint for the request authority.
func requestMetadataFromEnvoy(headers []Header, attributes map[string]*structpb.Struct) (RequestMetadata, error) {
	state := requestMetadataState{}
	for _, header := range headers {
		if err := state.addHeader(header); err != nil {
			return RequestMetadata{}, err
		}
	}
	if err := state.finalizeHostname(); err != nil {
		return RequestMetadata{}, err
	}
	if err := assignRequestMetadataAttributes(&state.metadata, attributes); err != nil {
		return RequestMetadata{}, err
	}
	if isModernRequestProtocol(state.metadata.Protocol) && state.invalidModernProtocolHeaderSeen {
		return RequestMetadata{}, errors.New("Envoy HTTP/2 or HTTP/3 request contains an invalid connection-specific or TE header")
	}
	return state.metadata, nil
}

type requestMetadataState struct {
	metadata RequestMetadata

	authority string
	host      string

	methodSeen    bool
	pathSeen      bool
	schemeSeen    bool
	authoritySeen bool
	hostSeen      bool

	invalidModernProtocolHeaderSeen bool
}

func (state *requestMetadataState) addHeader(header Header) error {
	name, err := normalizedRequestHeaderName(header.Name)
	if err != nil {
		return err
	}
	pseudo := strings.HasPrefix(name, ":")
	if !pseudo && name != "host" {
		// Only the request line and the host become metadata. The configured
		// header limits already bound every other value.
		return state.addOrdinaryHeader(name, string(header.Value))
	}
	value, err := boundedMetadataText(header.Value, name)
	if err != nil {
		return err
	}
	if pseudo {
		return state.addPseudoHeader(name, value)
	}
	return state.addOrdinaryHeader(name, value)
}

func (state *requestMetadataState) addPseudoHeader(name, value string) error {
	switch name {
	case ":method":
		return assignRequestMetadataText(&state.methodSeen, &state.metadata.Method, name, value)
	case ":path":
		return assignRequestMetadataText(&state.pathSeen, &state.metadata.URI, name, value)
	case ":scheme":
		return markRequestMetadataHeader(&state.schemeSeen, name)
	case ":authority":
		return assignRequestMetadataText(&state.authoritySeen, &state.authority, name, value)
	default:
		return errors.New("Envoy request contains an unsupported pseudo header")
	}
}

func (state *requestMetadataState) addOrdinaryHeader(name, value string) error {
	if name == "host" {
		if err := assignRequestMetadataText(&state.hostSeen, &state.host, "Host", value); err != nil {
			return err
		}
	}
	if isInvalidModernProtocolHeader(name, value) {
		state.invalidModernProtocolHeaderSeen = true
	}
	return nil
}

func assignRequestMetadataText(seen *bool, target *string, name, value string) error {
	if *seen {
		return fmt.Errorf("Envoy request contains multiple %s headers", name)
	}
	*target = value
	*seen = true
	return nil
}

func markRequestMetadataHeader(seen *bool, name string) error {
	if *seen {
		return fmt.Errorf("Envoy request contains multiple %s headers", name)
	}
	*seen = true
	return nil
}

func (state *requestMetadataState) finalizeHostname() error {
	if state.authoritySeen && state.hostSeen && !strings.EqualFold(state.authority, state.host) {
		return errors.New("Envoy :authority and Host headers disagree")
	}
	if state.authoritySeen {
		state.metadata.Hostname = state.authority
	} else if state.hostSeen {
		state.metadata.Hostname = state.host
	}
	if strings.TrimSpace(state.metadata.Hostname) == "" {
		return errors.New("Envoy request is missing :authority or Host")
	}
	return nil
}

func isInvalidModernProtocolHeader(name, value string) bool {
	return isHTTP1ConnectionSpecificHeader(name) || (name == "te" && !strings.EqualFold(strings.TrimSpace(value), "trailers"))
}

func assignRequestMetadataAttributes(metadata *RequestMetadata, attributes map[string]*structpb.Struct) error {
	textAssignments := []struct {
		attribute string
		assign    func(string)
	}{
		{"request.protocol", func(value string) { metadata.Protocol = value }},
		{"source.address", func(value string) { metadata.ClientAddress = envoyEndpointAddress(value) }},
		{"destination.address", func(value string) { metadata.ServerAddress = envoyEndpointAddress(value) }},
	}
	for _, assignment := range textAssignments {
		if err := assignEnvoyTextAttribute(attributes, assignment.attribute, assignment.assign); err != nil {
			return err
		}
	}

	portAssignments := []struct {
		attribute string
		assign    func(int)
	}{
		{"source.port", func(value int) { metadata.ClientPort = value }},
		{"destination.port", func(value int) { metadata.ServerPort = value }},
	}
	for _, assignment := range portAssignments {
		if err := assignEnvoyPortAttribute(attributes, assignment.attribute, assignment.assign); err != nil {
			return err
		}
	}
	return nil
}

func normalizedRequestHeaderName(name string) (string, error) {
	if name == "" {
		return "", errors.New("Envoy request header name is empty")
	}
	pseudoHeader := name[0] == ':'
	token := name
	if pseudoHeader {
		token = name[1:]
	}
	if !isHTTPHeaderToken(token) {
		return "", errors.New("Envoy request header name is invalid")
	}
	normalized := strings.ToLower(name)
	if pseudoHeader && name != normalized {
		return "", errors.New("Envoy request pseudo header must be lowercase")
	}
	return normalized, nil
}

func isHTTPHeaderToken(token string) bool {
	if token == "" {
		return false
	}
	for index := 0; index < len(token); index++ {
		switch character := token[index]; {
		case character >= 'a' && character <= 'z':
		case character >= 'A' && character <= 'Z':
		case character >= '0' && character <= '9':
		case strings.ContainsRune("!#$%&'*+-.^_`|~", rune(character)):
		default:
			return false
		}
	}
	return true
}

func isHTTP1ConnectionSpecificHeader(name string) bool {
	switch name {
	case "connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade":
		return true
	default:
		return false
	}
}

func isModernRequestProtocol(protocol string) bool {
	switch strings.ToLower(strings.TrimSpace(protocol)) {
	case "h2", "http2", "http/2", "http/2.0", "h3", "http3", "http/3", "http/3.0":
		return true
	default:
		return false
	}
}

func assignEnvoyTextAttribute(
	attributes map[string]*structpb.Struct,
	attribute string,
	assign func(string),
) error {
	value, found, err := envoyAttributeText(attributes, attribute)
	if err != nil {
		return err
	}
	if found {
		assign(value)
	}
	return nil
}

func assignEnvoyPortAttribute(
	attributes map[string]*structpb.Struct,
	attribute string,
	assign func(int),
) error {
	value, found, err := envoyAttributePort(attributes, attribute)
	if err != nil {
		return err
	}
	if found {
		assign(value)
	}
	return nil
}

// Envoy's standard address attributes may be rendered as host:port. The port
// is requested separately and remains authoritative, so strip only a valid
// socket-address wrapper before passing the host string to libmodsecurity.
// A bare IPv6 address or an unparseable host is retained exactly as Envoy sent
// it rather than guessed at.
func envoyEndpointAddress(value string) string {
	if host, _, err := net.SplitHostPort(value); err == nil {
		return host
	}
	return value
}

// maximumMetadataBytes equals the request-line size that the other hosts accept
// by default, so a long but valid target reaches the rules on every route.
const maximumMetadataBytes = 8192

func boundedMetadataText(value []byte, field string) (string, error) {
	if len(value) > maximumMetadataBytes {
		return "", fmt.Errorf("%s exceeds metadata limit", field)
	}
	text := string(value)
	if strings.ContainsAny(text, "\x00\r\n") {
		return "", fmt.Errorf("%s contains a forbidden control character", field)
	}
	return text, nil
}

func envoyAttributeText(attributes map[string]*structpb.Struct, name string) (string, bool, error) {
	value, found := envoyAttributeValue(attributes, name)
	if !found {
		return "", false, nil
	}
	if value == nil {
		return "", true, fmt.Errorf("Envoy attribute %s is empty", name)
	}
	kind, ok := value.GetKind().(*structpb.Value_StringValue)
	if !ok {
		return "", true, fmt.Errorf("Envoy attribute %s is not a string", name)
	}
	if len(kind.StringValue) > 4096 || strings.ContainsAny(kind.StringValue, "\x00\r\n") {
		return "", true, fmt.Errorf("Envoy attribute %s is invalid", name)
	}
	return kind.StringValue, true, nil
}

func envoyAttributePort(attributes map[string]*structpb.Struct, name string) (int, bool, error) {
	value, found := envoyAttributeValue(attributes, name)
	if !found {
		return 0, false, nil
	}
	if value == nil {
		return 0, true, fmt.Errorf("Envoy attribute %s is empty", name)
	}
	var parsed int64
	switch kind := value.GetKind().(type) {
	case *structpb.Value_NumberValue:
		if kind.NumberValue != float64(int64(kind.NumberValue)) {
			return 0, true, fmt.Errorf("Envoy attribute %s is not an integer", name)
		}
		parsed = int64(kind.NumberValue)
	case *structpb.Value_StringValue:
		var err error
		parsed, err = strconv.ParseInt(kind.StringValue, 10, 32)
		if err != nil {
			return 0, true, fmt.Errorf("Envoy attribute %s is not a port: %w", name, err)
		}
	default:
		return 0, true, fmt.Errorf("Envoy attribute %s is not a number", name)
	}
	if parsed < 0 || parsed > 65535 {
		return 0, true, fmt.Errorf("Envoy attribute %s is outside the port range", name)
	}
	return int(parsed), true, nil
}

// envoyAttributeValue supports the standard ext_proc namespace and the direct
// form used by small protobuf fixtures. The actual Envoy representation groups
// selected attributes under envoy.filters.http.ext_proc.
func envoyAttributeValue(attributes map[string]*structpb.Struct, name string) (*structpb.Value, bool) {
	for _, attributeSet := range attributes {
		if attributeSet == nil {
			continue
		}
		if value, found := attributeSet.GetFields()[name]; found {
			return value, true
		}
	}
	if direct, found := attributes[name]; found && direct != nil {
		if value, found := direct.GetFields()["value"]; found {
			return value, true
		}
	}
	return nil, false
}

func normalizeDecision(decision Decision) Decision {
	switch decision.Action {
	case ActionAllow:
		return allowDecision()
	case ActionDeny:
		if decision.Status < 400 || decision.Status > 599 {
			decision.Status = int(typev3.StatusCode_Forbidden)
		}
		return decision
	case ActionRedirect:
		// HeaderMutation writes this value directly into Location. Reject
		// controls before constructing the protobuf so an engine-provided
		// redirect can never create an additional response header or line.
		if !validRedirectURL(decision.RedirectURL) {
			return Decision{Action: ActionDeny, Status: int(typev3.StatusCode_Forbidden)}
		}
		if decision.Status < 300 || decision.Status > 399 {
			decision.Status = int(typev3.StatusCode_TemporaryRedirect)
		}
		return decision
	default:
		return Decision{Action: ActionDeny, Status: int(typev3.StatusCode_Forbidden)}
	}
}

func validRedirectURL(value string) bool {
	if value == "" || len(value) > maxRedirectURLBytes || !utf8.ValidString(value) {
		return false
	}
	for _, character := range value {
		// Header values must not contain controls (including CR/LF/NUL and
		// DEL) or raw whitespace. URLs can represent such data with percent
		// escapes, so rejecting the raw forms preserves normal absolute and
		// relative URL behavior without imposing an origin policy.
		if unicode.IsControl(character) || unicode.IsSpace(character) {
			return false
		}
	}
	return true
}

func (state *streamState) responseForDecision(phase processingPhase, decision Decision, responseDone bool) (*extprocv3.ProcessingResponse, bool, error) {
	if decision.disruptive() {
		if !state.responseCommitted {
			state.immediateResponse = true
			state.pendingHostAction = immediateHostAction(decision)
			return immediateResponse(decision), true, nil
		}
		state.resolveLateAction()
		if state.summary.LateAction == LateActionStrictRequested {
			// Envoy 1.40.2 ext_proc::sendImmediateResponse calls the encoder's
			// sendLocalReply. DownstreamFilterManager resets this HTTP stream
			// when non-informational headers have already reached the codec.
			// This sends a real host action, not a gRPC error masquerading as
			// a reset. Do not record a host-confirmed abort from Send alone.
			state.immediateResponse = true
			response := immediateResponse(decision)
			response.GetImmediateResponse().Details = "msconnector-ext-proc-late-decision"
			return response, true, nil
		}
		if state.summary.LateAction == LateActionLogged && state.responseStatus >= 100 && state.responseStatus <= 599 {
			state.pendingHostAction = &HostAction{
				Action:          AppliedActionLogOnly,
				VisibleStatus:   state.responseStatus,
				TransportResult: "log_only",
			}
		}
	}
	return continueResponse(phase), responseDone, nil
}

func immediateHostAction(decision Decision) *HostAction {
	action := AppliedActionDeny
	if decision.Action == ActionRedirect {
		action = AppliedActionRedirect
	}
	return &HostAction{
		Action:          action,
		VisibleStatus:   decision.Status,
		TransportResult: "http_status",
	}
}

// markResponseCommittedAfterSuccessfulContinue records the earliest point at
// which this service has permitted Envoy to continue a response downstream.
// It deliberately runs after stream.Send succeeds: a locally constructed
// HeadersResponse or a failed gRPC send cannot establish this boundary.
func (state *streamState) markResponseCommittedAfterSuccessfulContinue(ctx context.Context, request *extprocv3.ProcessingRequest, response *extprocv3.ProcessingResponse) error {
	if state == nil || state.responseCommitted || request == nil || response == nil {
		return nil
	}
	if request.GetResponseHeaders() == nil {
		return nil
	}
	headers := response.GetResponseHeaders()
	if headers == nil || headers.GetResponse() == nil || headers.GetResponse().GetStatus() != extprocv3.CommonResponse_CONTINUE {
		return nil
	}
	if committer, ok := state.transaction.(ResponseCommitter); ok {
		engineContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
		defer cancel()
		if err := committer.MarkResponseCommitted(engineContext); err != nil {
			return fmt.Errorf("mark Common response commit: %w", err)
		}
	}
	state.responseCommitted = true
	return nil
}

// recordSuccessfulResponseEvidence follows a known successful gRPC Send. The
// derived stream context can have reached its deadline in the same scheduling
// window, but that cannot undo an action already accepted by Envoy. Preserve
// its values while deliberately removing cancellation, then bound the Common
// bookkeeping by the configured cleanup grace. The individual bridge calls
// retain their tighter engine-operation limits.
func (state *streamState) recordSuccessfulResponseEvidence(ctx context.Context, request *extprocv3.ProcessingRequest, response *extprocv3.ProcessingResponse) error {
	if state.summary.LateAction == LateActionStrictRequested && response.GetImmediateResponse() != nil {
		state.summary.LateAction = LateActionStrictSent
	}
	if ctx == nil {
		ctx = context.Background()
	}
	evidenceContext, cancel := context.WithTimeout(context.WithoutCancel(ctx), state.config.cleanupTimeout())
	defer cancel()
	if err := state.markResponseCommittedAfterSuccessfulContinue(evidenceContext, request, response); err != nil {
		return err
	}
	if err := state.recordHostActionAfterSuccessfulResponse(evidenceContext); err != nil {
		return err
	}
	return nil
}

func (state *streamState) recordHostActionAfterSuccessfulResponse(ctx context.Context) error {
	if state == nil || state.pendingHostAction == nil {
		return nil
	}
	recorder, ok := state.transaction.(HostActionRecorder)
	if !ok {
		state.pendingHostAction = nil
		return nil
	}
	engineContext, cancel := context.WithTimeoutCause(ctx, state.config.engineTimeout(), errEngineOperationTimeout)
	defer cancel()
	if err := recorder.RecordHostAction(engineContext, *state.pendingHostAction); err != nil {
		return fmt.Errorf("record Common host action: %w", err)
	}
	state.pendingHostAction = nil
	return nil
}

func (state *streamState) resolveLateAction() {
	switch state.config.LateActionPolicy {
	case LateActionOff:
		state.summary.LateAction = LateActionNone
	case LateActionSafe:
		state.summary.LateAction = LateActionLogged
	case LateActionStrict:
		state.summary.LateAction = LateActionStrictRequested
	}
}

type processingPhase uint8

const (
	phaseRequestHeaders processingPhase = iota
	phaseResponseHeaders
	phaseRequestBody
	phaseResponseBody
	phaseRequestTrailers
	phaseResponseTrailers
)

func headerPhase(direction Direction) processingPhase {
	if direction == DirectionRequest {
		return phaseRequestHeaders
	}
	return phaseResponseHeaders
}

func bodyPhase(direction Direction) processingPhase {
	if direction == DirectionRequest {
		return phaseRequestBody
	}
	return phaseResponseBody
}

func trailerPhase(direction Direction) processingPhase {
	if direction == DirectionRequest {
		return phaseRequestTrailers
	}
	return phaseResponseTrailers
}

func continueResponse(phase processingPhase) *extprocv3.ProcessingResponse {
	common := &extprocv3.CommonResponse{Status: extprocv3.CommonResponse_CONTINUE}
	switch phase {
	case phaseRequestHeaders:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_RequestHeaders{RequestHeaders: &extprocv3.HeadersResponse{Response: common}}}
	case phaseResponseHeaders:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_ResponseHeaders{ResponseHeaders: &extprocv3.HeadersResponse{Response: common}}}
	case phaseRequestBody:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_RequestBody{RequestBody: &extprocv3.BodyResponse{Response: common}}}
	case phaseResponseBody:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_ResponseBody{ResponseBody: &extprocv3.BodyResponse{Response: common}}}
	case phaseRequestTrailers:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_RequestTrailers{RequestTrailers: &extprocv3.TrailersResponse{}}}
	default:
		return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_ResponseTrailers{ResponseTrailers: &extprocv3.TrailersResponse{}}}
	}
}

func trailerResponse(direction Direction) *extprocv3.ProcessingResponse {
	if direction == DirectionRequest {
		return continueResponse(phaseRequestTrailers)
	}
	return continueResponse(phaseResponseTrailers)
}

func immediateResponse(decision Decision) *extprocv3.ProcessingResponse {
	// Re-normalize at the final mutation sink. This protects the Envoy
	// location header even if a future caller bypasses the normal decision
	// path or a test engine returns an untrusted redirect directly.
	decision = normalizeDecision(decision)
	statusCode := typev3.StatusCode(decision.Status)
	response := &extprocv3.ImmediateResponse{
		Status:  &typev3.HttpStatus{Code: statusCode},
		Details: "msconnector-ext-proc-request-decision",
	}
	if decision.Action == ActionRedirect {
		response.Headers = &extprocv3.HeaderMutation{SetHeaders: []*corev3.HeaderValueOption{{
			Header:       &corev3.HeaderValue{Key: "location", RawValue: []byte(decision.RedirectURL)},
			AppendAction: corev3.HeaderValueOption_OVERWRITE_IF_EXISTS_OR_ADD,
		}}}
	}
	return &extprocv3.ProcessingResponse{Response: &extprocv3.ProcessingResponse_ImmediateResponse{ImmediateResponse: response}}
}

func (state *streamState) completionReason() CloseReason {
	if state.immediateResponse {
		if state.responseCommitted {
			return CloseLateImmediateResponse
		}
		return CloseImmediateResponse
	}
	if state.responseDone {
		return CloseResponseEOS
	}
	return ClosePeerEOF
}

func (state *streamState) close(reason CloseReason) error {
	if state.deferredCleanup.Load() {
		return nil
	}
	return state.closeOwned(reason)
}

func (state *streamState) closeOwned(reason CloseReason) error {
	if state.closed {
		return nil
	}
	state.closed = true
	state.summary.TransactionID = state.transactionID
	state.summary.CloseReason = reason
	summary := state.summary
	type cleanupResult struct {
		err   error
		fatal bool
	}
	resultChannel := make(chan cleanupResult, 1)
	go func() {
		var cleanupErr error
		if state.transaction != nil {
			cleanupContext, cancel := context.WithTimeout(context.Background(), state.config.cleanupTimeout())
			state.transaction.Close(cleanupContext, summary)
			cancel()
			if reporter, ok := state.transaction.(CleanupFailureReporter); ok {
				cleanupErr = reporter.CleanupFailure()
			}
		}
		observerErr := state.observer.Record(summary)
		if cleanupErr != nil {
			if observerErr != nil {
				resultChannel <- cleanupResult{err: fmt.Errorf("transaction cleanup: %w; metadata evidence: %w", cleanupErr, observerErr), fatal: true}
				return
			}
			resultChannel <- cleanupResult{err: cleanupErr, fatal: !IsTransactionLocalFailure(cleanupErr)}
			return
		}
		resultChannel <- cleanupResult{err: observerErr, fatal: observerErr != nil}
	}()
	timer := time.NewTimer(state.config.cleanupTimeout())
	defer timer.Stop()
	select {
	case result := <-resultChannel:
		if result.fatal {
			state.cleanupFailure = result.err
		}
		return result.err
	case <-timer.C:
		state.cleanupFailure = fmt.Errorf("ext_proc transaction cleanup remained blocked after bounded cleanup grace; controlled restart required")
		return state.cleanupFailure
	}
}

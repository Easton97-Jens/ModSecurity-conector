// SPDX-License-Identifier: Apache-2.0

package native_middleware

import (
	"context"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
)

type holdTestEngine struct{ tx *holdTestTransaction }

func (e holdTestEngine) Open(context.Context, Metadata) (Transaction, error) { return e.tx, nil }

type holdTestTransaction struct {
	denyRequest, denyResponse bool
	requestEOS, responseEOS   bool
}

func (tx *holdTestTransaction) ProcessHeaders(_ context.Context, direction Direction, _ []Header, _ bool) (Decision, error) {
	if direction == DirectionResponse && tx.denyResponse {
		return Decision{Action: ActionDeny, Status: http.StatusForbidden}, nil
	}
	return allowDecision(), nil
}
func (tx *holdTestTransaction) ProcessBody(_ context.Context, direction Direction, _ []byte, end bool) (Decision, error) {
	if end && direction == DirectionRequest {
		tx.requestEOS = true
		if tx.denyRequest {
			return Decision{Action: ActionDeny, Status: http.StatusForbidden}, nil
		}
	}
	if end && direction == DirectionResponse {
		tx.responseEOS = true
	}
	return allowDecision(), nil
}
func (*holdTestTransaction) Close(context.Context, Summary) {}

func TestRequestHoldGatesP2AndP3WithoutWaitingForP4(t *testing.T) {
	for _, test := range []struct {
		name                  string
		p2, p3                bool
		wantStatus, wantCalls int
	}{
		{"allow", false, false, 200, 1},
		{"deny request at EOS", true, false, 403, 0},
		{"deny response headers", false, true, 403, 1},
	} {
		t.Run(test.name, func(t *testing.T) {
			tx := &holdTestTransaction{denyRequest: test.p2, denyResponse: test.p3}
			recorder := httptest.NewRecorder()
			config := CreateConfig()
			config.EngineSocketPath = "/test/engine.sock"
			config.RequestHoldDirectory = t.TempDir()
			if err := os.Chmod(config.RequestHoldDirectory, 0700); err != nil {
				t.Fatal(err)
			}
			config.MaxRequestChunkBytes = 2
			calls := 0
			next := requestHoldTestHandler(t, tx, recorder, &calls)
			middleware, err := newWithEngine(next, config, "test", holdTestEngine{tx})
			if err != nil {
				t.Fatal(err)
			}
			middleware.ServeHTTP(recorder, httptest.NewRequest("POST", "http://example.test/", strings.NewReader("benign fixture")))
			if recorder.Code != test.wantStatus || calls != test.wantCalls {
				t.Fatalf("status=%d, handler calls=%d", recorder.Code, calls)
			}
			if test.p3 && (recorder.Result().Header.Get("X-From-App") != "" || strings.Contains(recorder.Body.String(), "first-")) {
				t.Error("application response passed a P3 deny")
			}
			entries, err := os.ReadDir(config.RequestHoldDirectory)
			if err != nil || len(entries) != 0 {
				t.Fatalf("request spool was not cleaned: %v, %v", entries, err)
			}
		})
	}
}

func requestHoldTestHandler(t *testing.T, tx *holdTestTransaction, recorder *httptest.ResponseRecorder, calls *int) http.Handler {
	t.Helper()
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		*calls = *calls + 1
		if !tx.requestEOS {
			t.Error("handler ran before P2 EOS")
		}
		data, err := io.ReadAll(r.Body)
		if err != nil || string(data) != "benign fixture" {
			t.Errorf("replayed body %q, err=%v", data, err)
		}
		w.Header().Set("X-From-App", "test")
		w.WriteHeader(200)
		_, _ = w.Write([]byte("first-"))
		if !tx.denyResponse && (recorder.Body.String() != "first-" || tx.responseEOS) {
			t.Error("first response bytes did not arrive before response EOS")
		}
		_, _ = w.Write([]byte("second"))
	})
}

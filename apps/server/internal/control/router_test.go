package control

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/gymynnym/rorotify/apps/server/internal/gam"
)

func TestConnectionLimitDoesNotAffectHealthChecks(t *testing.T) {
	hub, err := gam.NewHub(func(string) []gam.ICEServer { return []gam.ICEServer{} })
	if err != nil {
		t.Fatal(err)
	}
	router := Router(hub, "")
	status := func(path string) int {
		recorder := httptest.NewRecorder()
		router.ServeHTTP(recorder, httptest.NewRequest(http.MethodGet, path, nil))
		return recorder.Code
	}

	for range maxAttempts {
		if got := status("/v1/connect"); got != http.StatusBadRequest {
			t.Fatalf("expected an invalid upgrade response, got %d", got)
		}
	}
	if got := status("/v1/connect"); got != http.StatusTooManyRequests {
		t.Fatalf("connection limit returned %d", got)
	}
	if got := status("/health"); got != http.StatusOK {
		t.Fatalf("health check returned %d", got)
	}
}

func TestAttemptsExpireIndependentlyPerClient(t *testing.T) {
	limiter := connectionLimiter{attempts: make(map[string][]time.Time)}
	now := time.Now()
	for range maxAttempts {
		if !limiter.allow("first", now) {
			t.Fatal("limited too soon")
		}
	}
	if limiter.allow("first", now.Add(attemptWindow-time.Nanosecond)) {
		t.Fatal("window expired early")
	}
	if !limiter.allow("second", now) {
		t.Fatal("other client was limited")
	}
	if !limiter.allow("first", now.Add(attemptWindow)) {
		t.Fatal("expired attempts counted")
	}
}

func TestExpiredAddressesAreEvictedAtCapacity(t *testing.T) {
	limiter := connectionLimiter{attempts: make(map[string][]time.Time)}
	now := time.Now()
	for i := range maxAddresses {
		if !limiter.allow(fmt.Sprintf("client-%d", i), now) {
			t.Fatalf("client %d rejected before capacity", i)
		}
	}
	if limiter.allow("overflow", now) {
		t.Fatal("expected rejection while all addresses are active")
	}
	if !limiter.allow("fresh", now.Add(attemptWindow)) {
		t.Fatal("expected expired addresses to be evicted")
	}
	if len(limiter.attempts) != 1 {
		t.Fatalf("expected only fresh address to remain, got %d", len(limiter.attempts))
	}
}

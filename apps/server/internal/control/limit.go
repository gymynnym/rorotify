package control

import (
	"net/http"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
)

const (
	attemptWindow = time.Minute
	maxAttempts   = 20
	maxAddresses  = 4096
)

type connectionLimiter struct {
	mu       sync.Mutex
	attempts map[string][]time.Time
}

func limitConnections() gin.HandlerFunc {
	limiter := &connectionLimiter{attempts: make(map[string][]time.Time)}
	return func(c *gin.Context) {
		if !limiter.allow(c.ClientIP(), time.Now()) {
			c.AbortWithStatus(http.StatusTooManyRequests)
		}
	}
}

func (l *connectionLimiter) allow(ip string, now time.Time) bool {
	l.mu.Lock()
	defer l.mu.Unlock()

	attempts, exists := l.attempts[ip]
	recent := attempts[:0]
	for _, t := range attempts {
		if now.Sub(t) < attemptWindow {
			recent = append(recent, t)
		}
	}
	if len(recent) >= maxAttempts {
		l.attempts[ip] = recent
		return false
	}
	if !exists && len(l.attempts) >= maxAddresses {
		l.pruneLocked(now)
		if len(l.attempts) >= maxAddresses {
			return false
		}
	}
	l.attempts[ip] = append(recent, now)
	return true
}

func (l *connectionLimiter) pruneLocked(now time.Time) {
	for addr, attempts := range l.attempts {
		recent := attempts[:0]
		for _, t := range attempts {
			if now.Sub(t) < attemptWindow {
				recent = append(recent, t)
			}
		}
		if len(recent) == 0 {
			delete(l.attempts, addr)
		} else {
			l.attempts[addr] = recent
		}
	}
}

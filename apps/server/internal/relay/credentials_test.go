package relay

import (
	"bytes"
	"net"
	"testing"
	"time"

	"github.com/pion/turn/v5"
)

func TestIssuedCredentialsMatchAuthenticationAndExpire(t *testing.T) {
	now := time.Now()
	auth := newCredentials()
	auth.now = func() time.Time { return now }

	username, password := auth.issue("participant")
	request := &turn.RequestAttributes{Username: username, Realm: realm}
	name, key, ok := auth.authenticate(request)
	if !ok || name != username || !bytes.Equal(key, turn.GenerateAuthKey(username, realm, password)) {
		t.Fatal("issued credential did not match the relay authentication key")
	}

	now = now.Add(credentialLifetime + time.Second)
	if _, _, ok := auth.authenticate(request); ok {
		t.Fatal("accepted expired credentials")
	}
}

func TestPeerPermissions(t *testing.T) {
	for _, tc := range []struct {
		ip     string
		public bool
		local  bool
	}{
		{"192.0.2.1", true, true},
		{"192.168.0.1", false, true},
		{"127.0.0.1", false, true},
		{"0.0.0.0", false, false},
		{"224.0.0.1", false, false},
	} {
		t.Run(tc.ip, func(t *testing.T) {
			peer := net.ParseIP(tc.ip)
			public := Config{}
			local := Config{AllowPrivatePeers: true}
			if public.allowPeer(nil, peer) != tc.public || local.allowPeer(nil, peer) != tc.local {
				t.Fatal("unexpected relay permission")
			}
		})
	}
}

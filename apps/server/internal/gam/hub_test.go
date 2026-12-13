package gam

import (
	"crypto/mldsa"
	"encoding/base64"
	"errors"
	"testing"
	"time"
)

type testGroup struct {
	hub    *Hub
	id     string
	invite *mldsa.PrivateKey
}

func testKey(t *testing.T) *mldsa.PrivateKey {
	t.Helper()
	key, err := mldsa.GenerateKey(mldsa.MLDSA44())
	if err != nil {
		t.Fatal(err)
	}
	return key
}

func newTestGroup(t *testing.T) testGroup {
	t.Helper()
	hub, err := NewHub(func(string) []ICEServer { return []ICEServer{} })
	if err != nil {
		t.Fatal(err)
	}
	return testGroup{hub: hub, id: token(24), invite: testKey(t)}
}

func (g testGroup) connect(id string, key *mldsa.PrivateKey, create bool) (*Client, error) {
	message := Message{
		Kind:      "hello",
		Protocol:  protocol,
		Group:     g.id,
		ID:        id,
		Key:       base64.RawURLEncoding.EncodeToString(key.PublicKey().Bytes()),
		Create:    create,
		InviteKey: base64.RawURLEncoding.EncodeToString(g.invite.PublicKey().Bytes()),
	}
	nonce := g.hub.Challenge().Nonce
	text := helloText(nonce, message)
	message.Signature = sign(key, text)
	message.Proof = sign(g.invite, text)
	return g.hub.Join(nonce, message)
}

func (g testGroup) join(t *testing.T, create bool) (*Client, *mldsa.PrivateKey) {
	t.Helper()
	key := testKey(t)
	client, err := g.connect(token(24), key, create)
	if err != nil {
		t.Fatal(err)
	}
	return client, key
}

func (g testGroup) send(t *testing.T, sender *Client, message Message) {
	t.Helper()
	if err := g.hub.dispatch(sender, message); err != nil {
		t.Fatalf("%s: %v", message.Kind, err)
	}
}

func TestRoomCapacityAndExpiry(t *testing.T) {
	group := newTestGroup(t)
	now := time.Now()
	group.hub.now = func() time.Time { return now }
	host, _ := group.join(t, true)
	for range maxParticipants - 1 {
		member, _ := group.join(t, false)
		group.send(t, host, Message{Kind: "admit", ID: member.peer.ID})
	}
	if _, err := group.connect(token(24), testKey(t), false); err == nil {
		t.Fatal("room admitted too many participants")
	}

	now = now.Add(heartbeatTimeout - time.Second)
	group.hub.Expire()
	if len(group.hub.rooms[group.id].clients) != maxParticipants {
		t.Fatal("early expiry")
	}
	now = now.Add(time.Second)
	group.hub.Expire()
	if len(group.hub.rooms) != 0 {
		t.Fatal("expired room retained")
	}
}

func TestJoinConcealsMissingRoomAndIdentityCollision(t *testing.T) {
	group := newTestGroup(t)
	host, key := group.join(t, true)
	if _, err := group.connect(host.peer.ID, key, false); !errors.Is(err, errRoomNotFound) {
		t.Fatal("collision disclosed")
	}
	missing := group
	missing.id = token(24)
	if _, err := missing.connect(host.peer.ID, key, false); !errors.Is(err, errRoomNotFound) {
		t.Fatal("missing group disclosed")
	}
	wrongInvite := group
	wrongInvite.invite = testKey(t)
	if _, err := wrongInvite.connect(token(24), testKey(t), false); !errors.Is(err, errRoomNotFound) {
		t.Fatal("invalid invite accepted")
	}
}

func TestResumedSessionRejectsStaleSocket(t *testing.T) {
	group := newTestGroup(t)
	old, key := group.join(t, true)
	group.hub.Detach(old)
	if _, err := group.connect(old.peer.ID, testKey(t), false); !errors.Is(err, errRoomNotFound) {
		t.Fatal("resumed with the wrong key")
	}
	resumed, err := group.connect(old.peer.ID, key, false)
	if err != nil {
		t.Fatal(err)
	}

	group.hub.Detach(old)
	if !resumed.connected || resumed.peer != old.peer || !resumed.admitted {
		t.Fatal("resumed session lost membership")
	}
	if group.hub.dispatch(old, Message{Kind: "leave"}) == nil {
		t.Fatal("stale connection retained authority")
	}
	group.send(t, resumed, Message{Kind: "heartbeat"})
}

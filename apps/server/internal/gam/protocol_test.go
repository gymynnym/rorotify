package gam

import (
	"encoding/json"
	"strings"
	"testing"
)

func TestIdentifierAlphabetAndLength(t *testing.T) {
	valid := strings.Repeat("Aa0-_bC1", 4)
	if !validID(valid) {
		t.Fatal("valid participant ID rejected")
	}
	for _, id := range []string{
		valid[:31], valid + "a", valid[:31] + "=", valid[:31] + "/", valid[:31] + "\n",
	} {
		if validID(id) {
			t.Errorf("unexpected valid ID %q", id)
		}
	}
}

func readResponse[T any](t *testing.T, client *Client) T {
	t.Helper()
	var response T
	select {
	case data := <-client.Outgoing():
		if err := json.Unmarshal(data, &response); err != nil {
			t.Fatal(err)
		}
	default:
		t.Fatal("missing control response")
	}
	return response
}

func TestPendingClientCanSignalButCannotAdmit(t *testing.T) {
	group := newTestGroup(t)
	host, _ := group.join(t, true)
	initial := readResponse[viewResponse](t, host)
	if initial.Kind != "view" || initial.View.Pending == nil || initial.ICE == nil {
		t.Fatal("missing initial view fields")
	}

	member, _ := group.join(t, false)
	readResponse[viewResponse](t, host)
	readResponse[viewResponse](t, member)
	signal := Message{Kind: "signal", To: host.peer.ID, Data: "offer", Signature: "signature"}
	group.hub.Handle(member, signal)
	received := readResponse[signalResponse](t, host)
	if received.Kind != signal.Kind || received.From != member.peer.ID ||
		received.Data != signal.Data || received.Signature != signal.Signature {
		t.Fatal("signal content changed")
	}

	group.hub.Handle(member, Message{Kind: "admit", ID: member.peer.ID})
	response := readResponse[map[string]string](t, member)
	if response["kind"] != "error" || response["message"] == "" || member.admitted {
		t.Fatal("pending participant could admit itself")
	}
}

package gam

import "testing"

func TestSuccessionSkipsPendingClientsAndPreservesJoinOrder(t *testing.T) {
	group := newTestGroup(t)
	host, _ := group.join(t, true)
	pending, _ := group.join(t, false)
	first, _ := group.join(t, false)
	second, _ := group.join(t, false)
	group.send(t, host, Message{Kind: "admit", ID: second.peer.ID})
	group.send(t, host, Message{Kind: "admit", ID: first.peer.ID})

	room := group.hub.rooms[group.id]
	if group.hub.dispatch(host, Message{Kind: "transfer", ID: pending.peer.ID}) == nil {
		t.Fatal("pending participant became a candidate")
	}
	group.send(t, host, Message{Kind: "leave"})
	if room.candidate != first.peer.ID {
		t.Fatal("succession used admission order")
	}
	group.send(t, first, Message{Kind: "leave"})
	if room.candidate != second.peer.ID {
		t.Fatal("departing candidate was not replaced")
	}
	group.send(t, second, Message{Kind: "leave"})
	if pending.connected || group.hub.rooms[group.id] != nil {
		t.Fatal("pending clients kept the room alive")
	}
}

func TestDelegationRequiresReadyAndIgnoresRepeatedAcknowledgement(t *testing.T) {
	group := newTestGroup(t)
	host, _ := group.join(t, true)
	member, _ := group.join(t, false)
	group.send(t, host, Message{Kind: "admit", ID: member.peer.ID})
	room := group.hub.rooms[group.id]
	previous := room.view()

	group.send(t, host, Message{Kind: "transfer", ID: member.peer.ID})
	if room.host != "" || room.candidate != member.peer.ID || room.epoch != previous.Epoch+1 {
		t.Fatal("transfer did not start a new succession")
	}
	group.send(t, member, Message{Kind: "ready"})
	queued := len(member.out)
	group.send(t, member, Message{Kind: "ready"})
	if room.host != member.peer.ID || room.candidate != "" || len(member.out) != queued {
		t.Fatal("repeated ready changed the room")
	}
}

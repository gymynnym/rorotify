package gam

import (
	"strings"
	"testing"
)

func TestCommitRequiresEverySignatureAndSuccessorRestoresReceipt(t *testing.T) {
	group := newTestGroup(t)
	host, hostKey := group.join(t, true)
	member, memberKey := group.join(t, false)
	group.send(t, host, Message{Kind: "admit", ID: member.peer.ID})

	room := group.hub.rooms[group.id]
	view := room.view()
	digest := strings.Repeat("A", digestLength)
	text := ackText(view, 1, digest)
	hostVote := Vote{ID: host.peer.ID, Signature: sign(hostKey, text)}
	message := Message{
		Kind:     "confirm",
		Version:  view.Version,
		Epoch:    view.Epoch,
		Revision: 1,
		Digest:   digest,
		Request:  token(24),
		Votes:    []Vote{hostVote},
	}
	if group.hub.dispatch(host, message) == nil {
		t.Fatal("partial acknowledgements accepted")
	}
	message.Votes = append(message.Votes, hostVote)
	if group.hub.dispatch(host, message) == nil {
		t.Fatal("duplicate acknowledgements accepted")
	}
	message.Votes[1] = Vote{ID: member.peer.ID, Signature: sign(memberKey, text)}
	group.send(t, host, message)
	if group.hub.dispatch(host, message) == nil {
		t.Fatal("replayed revision accepted")
	}

	receipt := room.committed
	if !verify(group.hub.Challenge().Key, receipt.text(group.id), receipt.Signature) {
		t.Fatal("invalid receipt")
	}
	group.send(t, host, Message{Kind: "leave"})
	if room.candidate != member.peer.ID || room.host != "" || room.committed != receipt {
		t.Fatal("unsafe host promotion")
	}
	if group.hub.dispatch(member, Message{Kind: "ready", Revision: 0}) == nil {
		t.Fatal("stale successor accepted")
	}
	group.send(t, member, Message{Kind: "ready", Revision: 1, Digest: digest})
	if room.host != member.peer.ID {
		t.Fatal("successor did not become host")
	}
}

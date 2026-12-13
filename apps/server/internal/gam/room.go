package gam

import (
	"cmp"
	"errors"
	"slices"
	"time"
)

const (
	maxSignalBytes   = 128 * 1024
	heartbeatTimeout = 15 * time.Second
)

type room struct {
	id        string
	inviteKey string
	clients   map[string]*Client
	nextRank  uint64

	host      string
	candidate string
	epoch     uint64
	version   uint64
	committed Receipt
}

func newRoom(id, inviteKey, host string) *room {
	return &room{
		id:        id,
		inviteKey: inviteKey,
		clients:   make(map[string]*Client),
		nextRank:  1,
		host:      host,
		epoch:     1,
		version:   1,
	}
}

func (r *room) contains(client *Client) bool {
	return r.clients[client.peer.ID] == client
}

func (r *room) view() View {
	view := View{
		Group:     r.id,
		Version:   r.version,
		Epoch:     r.epoch,
		Host:      r.host,
		Candidate: r.candidate,
		Members:   []Peer{},
		Pending:   []Peer{},
		Committed: r.committed,
	}
	for _, client := range r.clients {
		if client.admitted {
			view.Members = append(view.Members, client.peer)
		} else {
			view.Pending = append(view.Pending, client.peer)
		}
	}
	slices.SortFunc(view.Members, byRank)
	slices.SortFunc(view.Pending, byRank)
	return view
}

func (r *room) expired(now time.Time) []string {
	var ids []string
	for id, client := range r.clients {
		if now.Sub(client.lastHeartbeat) >= heartbeatTimeout {
			ids = append(ids, id)
		}
	}
	slices.Sort(ids)
	return ids
}

func byRank(a, b Peer) int {
	return cmp.Compare(a.Rank, b.Rank)
}

func (r *room) signal(sender *Client, message Message) error {
	target := r.clients[message.To]
	if target == nil || target == sender || len(message.Data) > maxSignalBytes {
		return errors.New("failed to relay gam signaling message")
	}
	target.send(wire(signalResponse{
		Kind:      "signal",
		From:      sender.peer.ID,
		Data:      message.Data,
		Signature: message.Signature,
	}))
	return nil
}

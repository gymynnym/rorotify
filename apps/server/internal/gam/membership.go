package gam

import (
	"errors"
	"time"
)

const maxParticipants = 5

func (r *room) join(hello Message, now time.Time) (*Client, error) {
	var client *Client
	if previous := r.clients[hello.ID]; previous != nil {
		if previous.connected || previous.peer.Key != hello.Key {
			return nil, errRoomNotFound
		}
		client = newClient(r.id, previous.peer, previous.admitted, now)
	} else {
		if len(r.clients) >= maxParticipants {
			return nil, errors.New("gam room is full")
		}
		peer := Peer{ID: hello.ID, Key: hello.Key, Rank: r.nextRank}
		r.nextRank++
		client = newClient(r.id, peer, hello.Create, now)
	}
	r.clients[hello.ID] = client
	return client, nil
}

func (r *room) admit(sender *Client, id string) error {
	if sender.peer.ID != r.host {
		return errors.New("gam host permission required")
	}
	member := r.clients[id]
	if member == nil || member.admitted {
		return errors.New("cannot admit gam member")
	}
	member.admitted = true
	r.version++
	return nil
}

func (r *room) remove(id string) {
	client := r.clients[id]
	delete(r.clients, id)
	client.connected = false
	if client.admitted {
		r.version++
	}
	if r.host == id || r.candidate == id {
		r.startSuccession(r.firstMember())
	}
}

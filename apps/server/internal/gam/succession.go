package gam

import "errors"

func (r *room) transfer(sender *Client, id string) error {
	target := r.clients[id]
	if sender.peer.ID != r.host || target == nil || !target.admitted || target == sender {
		return errors.New("cannot transfer gam host")
	}
	r.startSuccession(id)
	return nil
}

func (r *room) startSuccession(candidate string) {
	r.host = ""
	r.candidate = candidate
	r.epoch++
}

func (r *room) ready(sender *Client, message Message) (bool, error) {
	id := sender.peer.ID
	matches := message.Revision == r.committed.Revision && message.Digest == r.committed.Digest
	if matches && id == r.host && r.candidate == "" {
		return false, nil
	}
	if !matches || id != r.candidate {
		return false, errors.New("gam succession state mismatch")
	}
	r.host = id
	r.candidate = ""
	return true, nil
}

func (r *room) firstMember() string {
	var first *Client
	for _, client := range r.clients {
		if client.admitted && (first == nil || client.peer.Rank < first.peer.Rank) {
			first = client
		}
	}
	if first == nil {
		return ""
	}
	return first.peer.ID
}

package gam

import (
	"crypto/mldsa"
	"errors"
)

const digestLength = 64

func (r *room) confirm(host *Client, message Message, key *mldsa.PrivateKey) error {
	if !r.canCommit(host, message) {
		return errors.New("gam commit version mismatch")
	}
	if err := r.verifyVotes(message); err != nil {
		return err
	}

	receipt := Receipt{
		Version:  r.version,
		Epoch:    r.epoch,
		Revision: message.Revision,
		Digest:   message.Digest,
		Request:  message.Request,
		HostKey:  host.peer.Key,
	}
	receipt.Signature = sign(key, receipt.text(r.id))
	r.committed = receipt

	payload := wire(commitResponse{Kind: "committed", Receipt: receipt})
	for _, member := range r.clients {
		if member.admitted {
			member.send(payload)
		}
	}
	return nil
}

func (r *room) canCommit(sender *Client, message Message) bool {
	return sender.peer.ID == r.host &&
		message.Version == r.version &&
		message.Epoch == r.epoch &&
		message.Revision == r.committed.Revision+1 &&
		len(message.Digest) == digestLength &&
		validID(message.Request)
}

func (r *room) verifyVotes(message Message) error {
	view := r.view()
	if len(message.Votes) != len(view.Members) {
		return errors.New("gam member acknowledgements required")
	}

	text := ackText(view, message.Revision, message.Digest)
	seen := make(map[string]bool, len(message.Votes))
	for _, vote := range message.Votes {
		member := r.clients[vote.ID]
		if member == nil || !member.admitted || seen[vote.ID] || !verify(member.peer.Key, text, vote.Signature) {
			return errors.New("failed to verify gam acknowledgement")
		}
		seen[vote.ID] = true
	}
	return nil
}

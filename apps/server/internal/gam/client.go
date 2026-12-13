package gam

import (
	"time"
)

const outboundBuffer = 64

type Client struct {
	peer          Peer
	group         string
	admitted      bool
	connected     bool
	lastHeartbeat time.Time
	out           chan []byte
}

func newClient(group string, peer Peer, admitted bool, now time.Time) *Client {
	return &Client{
		peer:          peer,
		group:         group,
		admitted:      admitted,
		connected:     true,
		lastHeartbeat: now,
		out:           make(chan []byte, outboundBuffer),
	}
}

func (c *Client) Outgoing() <-chan []byte {
	return c.out
}

func (c *Client) send(payload []byte) {
	if !c.connected {
		return
	}
	select {
	case c.out <- payload:
	default:
		c.connected = false
	}
}

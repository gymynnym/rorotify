package gam

import (
	"crypto/mldsa"
	"errors"
	"sync"
	"time"
)

const maxRooms = 256

var errRoomNotFound = errors.New("room not found")

type Hub struct {
	mu    sync.Mutex
	rooms map[string]*room
	key   *mldsa.PrivateKey
	ice   func(string) []ICEServer
	now   func() time.Time
}

func NewHub(ice func(string) []ICEServer) (*Hub, error) {
	key, err := mldsa.GenerateKey(mldsa.MLDSA44())
	if err != nil {
		return nil, err
	}
	return &Hub{
		rooms: make(map[string]*room),
		key:   key,
		ice:   ice,
		now:   time.Now,
	}, nil
}

func (h *Hub) Join(nonce string, hello Message) (*Client, error) {
	text := helloText(nonce, hello)
	if hello.Protocol != protocol || !validID(hello.Group) || !validID(hello.ID) {
		return nil, errRoomNotFound
	}
	if !verify(hello.Key, text, hello.Signature) {
		return nil, errRoomNotFound
	}

	h.mu.Lock()
	defer h.mu.Unlock()

	group := h.rooms[hello.Group]
	if hello.Create {
		if group != nil || len(h.rooms) >= maxRooms {
			return nil, errRoomNotFound
		}
		group = newRoom(hello.Group, hello.InviteKey, hello.ID)
	}
	if group == nil || !verify(group.inviteKey, text, hello.Proof) {
		return nil, errRoomNotFound
	}

	client, err := group.join(hello, h.now())
	if err != nil {
		return nil, err
	}
	h.rooms[group.id] = group
	h.broadcast(group)
	return client, nil
}

func (h *Hub) Detach(client *Client) {
	h.mu.Lock()
	defer h.mu.Unlock()

	if group := h.rooms[client.group]; group != nil && group.contains(client) {
		client.connected = false
	}
}

func (h *Hub) Handle(client *Client, message Message) {
	h.mu.Lock()
	defer h.mu.Unlock()

	if err := h.dispatch(client, message); err != nil {
		client.send(wire(ErrorResponse(err)))
	}
}

func (h *Hub) dispatch(client *Client, message Message) error {
	group := h.rooms[client.group]
	if group == nil || !group.contains(client) || !client.connected {
		return errRoomNotFound
	}

	changed := true
	var err error
	switch message.Kind {
	case "heartbeat":
		client.lastHeartbeat = h.now()
		client.send(wire(map[string]string{"kind": "heartbeat"}))
		return nil
	case "signal":
		return group.signal(client, message)
	case "confirm":
		return group.confirm(client, message, h.key)
	case "leave":
		h.remove(group, client.peer.ID)
		return nil
	case "admit":
		err = group.admit(client, message.ID)
	case "transfer":
		err = group.transfer(client, message.ID)
	case "ready":
		changed, err = group.ready(client, message)
	default:
		return errors.New("unsupported gam control request")
	}
	if err == nil && changed {
		h.broadcast(group)
	}
	return err
}

func (h *Hub) broadcast(group *room) {
	view := group.view()
	for _, client := range group.clients {
		client.send(wire(viewResponse{
			Kind: "view",
			View: view,
			ICE:  h.ice(client.peer.ID),
		}))
	}
}

func (h *Hub) remove(group *room, id string) {
	group.remove(id)
	if group.host == "" && group.candidate == "" {
		for _, client := range group.clients {
			client.connected = false
		}
		delete(h.rooms, group.id)
		return
	}
	h.broadcast(group)
}

func (h *Hub) Expire() {
	h.mu.Lock()
	defer h.mu.Unlock()

	now := h.now()
	for _, group := range h.rooms {
		for _, id := range group.expired(now) {
			h.remove(group, id)
			if h.rooms[group.id] == nil {
				break
			}
		}
	}
}

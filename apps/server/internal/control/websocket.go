package control

import (
	"time"

	"github.com/gorilla/websocket"

	"github.com/gymynnym/rorotify/apps/server/internal/gam"
)

const (
	messageLimit     = 256 * 1024
	handshakeTimeout = 10 * time.Second
	readTimeout      = 15 * time.Second
	writeTimeout     = 5 * time.Second
)

func serveConnection(hub *gam.Hub, conn *websocket.Conn) {
	conn.SetReadLimit(messageLimit)
	client := handshake(hub, conn)
	if client == nil {
		return
	}
	defer hub.Detach(client)

	done := make(chan struct{})
	defer close(done)
	go writeMessages(conn, client.Outgoing(), done)

	for {
		if err := conn.SetReadDeadline(time.Now().Add(readTimeout)); err != nil {
			return
		}
		var message gam.Message
		if err := conn.ReadJSON(&message); err != nil {
			return
		}
		hub.Handle(client, message)
		if message.Kind == "leave" {
			return
		}
	}
}

func handshake(hub *gam.Hub, conn *websocket.Conn) *gam.Client {
	challenge := hub.Challenge()
	if err := writeJSON(conn, challenge); err != nil {
		return nil
	}
	if err := conn.SetReadDeadline(time.Now().Add(handshakeTimeout)); err != nil {
		return nil
	}

	var hello gam.Message
	if err := conn.ReadJSON(&hello); err != nil || hello.Kind != "hello" {
		return nil
	}

	client, err := hub.Join(challenge.Nonce, hello)
	if err != nil {
		_ = writeJSON(conn, gam.ErrorResponse(err))
		return nil
	}
	return client
}

func writeJSON(conn *websocket.Conn, value any) error {
	if err := conn.SetWriteDeadline(time.Now().Add(writeTimeout)); err != nil {
		return err
	}
	return conn.WriteJSON(value)
}

func writeMessages(conn *websocket.Conn, outgoing <-chan []byte, done <-chan struct{}) {
	for {
		select {
		case <-done:
			return
		case payload := <-outgoing:
			if err := conn.SetWriteDeadline(time.Now().Add(writeTimeout)); err != nil {
				_ = conn.Close()
				return
			}
			if err := conn.WriteMessage(websocket.TextMessage, payload); err != nil {
				_ = conn.Close()
				return
			}
		}
	}
}

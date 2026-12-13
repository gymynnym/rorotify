package gam

import (
	"encoding/json"
	"fmt"
)

const protocol = "rorotify-gam-mls-pq-1"

type Challenge struct {
	Kind  string `json:"kind"`
	Nonce string `json:"nonce"`
	Key   string `json:"key"`
}

type Peer struct {
	ID   string `json:"id"`
	Key  string `json:"key"`
	Rank uint64 `json:"rank"`
}

type Vote struct {
	ID        string `json:"id"`
	Signature string `json:"signature"`
}

type Receipt struct {
	Version   uint64 `json:"version"`
	Epoch     uint64 `json:"epoch"`
	Revision  uint64 `json:"revision"`
	Digest    string `json:"digest"`
	Request   string `json:"request"`
	HostKey   string `json:"host_key"`
	Signature string `json:"signature"`
}

func (r Receipt) text(group string) string {
	return fmt.Sprintf("receipt\n%s\n%s\n%d\n%d\n%d\n%s\n%s\n%s",
		protocol, group, r.Version, r.Epoch, r.Revision, r.Digest, r.Request, r.HostKey,
	)
}

type View struct {
	Group     string  `json:"group"`
	Version   uint64  `json:"version"`
	Epoch     uint64  `json:"epoch"`
	Host      string  `json:"host"`
	Candidate string  `json:"candidate"`
	Members   []Peer  `json:"members"`
	Pending   []Peer  `json:"pending"`
	Committed Receipt `json:"committed"`
}

type ICEServer struct {
	URLs       []string `json:"urls"`
	Username   string   `json:"username"`
	Credential string   `json:"credential"`
}

type Message struct {
	Kind      string `json:"kind"`
	Protocol  string `json:"protocol"`
	Group     string `json:"group"`
	ID        string `json:"id"`
	Key       string `json:"key"`
	InviteKey string `json:"invite_key"`
	Proof     string `json:"proof"`
	Signature string `json:"signature"`
	Create    bool   `json:"create"`
	To        string `json:"to"`
	Data      string `json:"data"`
	Version   uint64 `json:"version"`
	Epoch     uint64 `json:"epoch"`
	Revision  uint64 `json:"revision"`
	Digest    string `json:"digest"`
	Request   string `json:"request"`
	Votes     []Vote `json:"votes"`
}

type viewResponse struct {
	Kind string      `json:"kind"`
	View View        `json:"view"`
	ICE  []ICEServer `json:"ice"`
}

type signalResponse struct {
	Kind      string `json:"kind"`
	From      string `json:"from"`
	Data      string `json:"data"`
	Signature string `json:"signature"`
}

type commitResponse struct {
	Kind    string  `json:"kind"`
	Receipt Receipt `json:"receipt"`
}

func ErrorResponse(err error) map[string]string {
	return map[string]string{"kind": "error", "message": err.Error()}
}

func helloText(nonce string, m Message) string {
	return fmt.Sprintf("hello\n%s\n%s\n%s\n%s\n%s\n%t",
		protocol, nonce, m.Group, m.ID, m.Key, m.Create,
	)
}

func ackText(v View, revision uint64, digest string) string {
	return fmt.Sprintf("ack\n%s\n%s\n%d\n%d\n%d\n%s", protocol, v.Group, v.Version, v.Epoch, revision, digest)
}

func wire(value any) []byte {
	p, err := json.Marshal(value)
	if err != nil {
		panic("failed to marshal gam control message")
	}
	return p
}

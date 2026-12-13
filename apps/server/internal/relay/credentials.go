package relay

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/pion/turn/v5"
)

const credentialLifetime = 10 * time.Minute

type credentials struct {
	secret []byte
	now    func() time.Time
}

func newCredentials() credentials {
	var secret [32]byte
	rand.Read(secret[:])
	return credentials{
		secret: []byte(base64.RawURLEncoding.EncodeToString(secret[:])),
		now:    time.Now,
	}
}

func (c credentials) password(username string) string {
	mac := hmac.New(sha256.New, c.secret)
	mac.Write([]byte(username))
	return base64.StdEncoding.EncodeToString(mac.Sum(nil))
}

func (c credentials) issue(id string) (string, string) {
	expires := c.now().Add(credentialLifetime).Unix()
	username := fmt.Sprintf("%d:%s", expires, id)
	return username, c.password(username)
}

func (c credentials) authenticate(request *turn.RequestAttributes) (string, []byte, bool) {
	username := request.Username
	timestamp, _, _ := strings.Cut(username, ":")
	expires, err := strconv.ParseInt(timestamp, 10, 64)
	if err != nil || c.now().Unix() > expires {
		return "", nil, false
	}

	key := turn.GenerateAuthKey(username, request.Realm, c.password(username))
	return username, key, true
}

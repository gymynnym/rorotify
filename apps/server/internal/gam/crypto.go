package gam

import (
	"crypto/mldsa"
	"crypto/rand"
	"encoding/base64"
)

func (h *Hub) Challenge() Challenge {
	return Challenge{
		Kind:  "challenge",
		Nonce: token(24),
		Key:   base64.RawURLEncoding.EncodeToString(h.key.PublicKey().Bytes()),
	}
}

func token(n int) string {
	p := make([]byte, n)
	if _, err := rand.Read(p); err != nil {
		panic("failed to generate random bytes")
	}
	return base64.RawURLEncoding.EncodeToString(p)
}

func validID(s string) bool {
	if len(s) != 32 {
		return false
	}
	decoded, err := base64.RawURLEncoding.DecodeString(s)
	return err == nil && len(decoded) == 24
}

func publicKey(text string) (*mldsa.PublicKey, error) {
	decoded, err := base64.RawURLEncoding.DecodeString(text)
	if err != nil {
		return nil, err
	}
	return mldsa.NewPublicKey(mldsa.MLDSA44(), decoded)
}

func verify(key, text, signature string) bool {
	public, err := publicKey(key)
	if err != nil {
		return false
	}
	sig, err := base64.RawURLEncoding.DecodeString(signature)
	return err == nil && mldsa.Verify(public, []byte(text), sig, nil) == nil
}

func sign(key *mldsa.PrivateKey, text string) string {
	sig, err := key.Sign(rand.Reader, []byte(text), nil)
	if err != nil {
		panic("failed to generate gam signature")
	}
	return base64.RawURLEncoding.EncodeToString(sig)
}

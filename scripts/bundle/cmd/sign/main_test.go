package main

import (
	"bytes"
	"crypto/ed25519"
	"encoding/base64"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestKeygenAndSignRoundTrip(t *testing.T) {
	var out bytes.Buffer
	if err := run([]string{"--keygen"}, &out); err != nil {
		t.Fatal(err)
	}
	var privB64, pubB64 string
	for line := range strings.SplitSeq(strings.TrimSpace(out.String()), "\n") {
		if value, ok := strings.CutPrefix(line, "private_key="); ok {
			privB64 = value
		}
		if value, ok := strings.CutPrefix(line, "public_key="); ok {
			pubB64 = value
		}
	}
	if privB64 == "" || pubB64 == "" {
		t.Fatalf("unexpected keygen output: %q", out.String())
	}

	dir := t.TempDir()
	input := filepath.Join(dir, "SHA256SUMS.txt")
	output := filepath.Join(dir, "SHA256SUMS.txt.sig")
	pubFile := filepath.Join(dir, "update-public-key.txt")
	content := []byte("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  rorotify-client-v0.2.0-macos-arm64.zip\n")
	if err := os.WriteFile(input, content, 0o644); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(pubFile, []byte(pubB64+"\n"), 0o644); err != nil {
		t.Fatal(err)
	}

	if err := signFile(input, output, pubFile, privB64); err != nil {
		t.Fatal(err)
	}
	sigText, err := os.ReadFile(output)
	if err != nil {
		t.Fatal(err)
	}
	sig, err := base64.StdEncoding.DecodeString(strings.TrimSpace(string(sigText)))
	if err != nil {
		t.Fatal(err)
	}
	pub, err := readPublicKey(pubFile)
	if err != nil {
		t.Fatal(err)
	}
	if !verifyPayload(pub, content, sig) {
		t.Fatal("expected generated signature to verify")
	}
	tampered := append([]byte(nil), content...)
	tampered[0] = 'f'
	if verifyPayload(pub, tampered, sig) {
		t.Fatal("expected tampered payload to fail verification")
	}
}

func TestSignRejectsMismatchedPublicKeyAndInvalidInputs(t *testing.T) {
	dir := t.TempDir()
	input := filepath.Join(dir, "SHA256SUMS.txt")
	output := filepath.Join(dir, "SHA256SUMS.txt.sig")
	pubFile := filepath.Join(dir, "update-public-key.txt")
	if err := os.WriteFile(input, []byte("checksum\n"), 0o644); err != nil {
		t.Fatal(err)
	}

	seedA := bytes.Repeat([]byte{0x11}, ed25519.SeedSize)
	seedB := bytes.Repeat([]byte{0x22}, ed25519.SeedSize)
	pubB := ed25519.NewKeyFromSeed(seedB).Public().(ed25519.PublicKey)
	if err := os.WriteFile(pubFile, []byte(base64.StdEncoding.EncodeToString(pubB)+"\n"), 0o644); err != nil {
		t.Fatal(err)
	}

	if err := signFile(input, output, pubFile, base64.StdEncoding.EncodeToString(seedA)); err == nil {
		t.Fatal("expected mismatched public key to fail")
	}
	if err := signFile(input, output, "", ""); err == nil {
		t.Fatal("expected empty private key to fail")
	}
	if err := signFile(input, output, "", base64.StdEncoding.EncodeToString([]byte("short"))); err == nil {
		t.Fatal("expected short seed to fail")
	}
}

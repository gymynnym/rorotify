package main

import (
	"crypto/ed25519"
	"crypto/rand"
	"crypto/subtle"
	"encoding/base64"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"strings"
)

const (
	domainPrefix = "rorotify-client-update-v1\n"
	keyEnvVar    = "ROROTIFY_UPDATE_SIGNING_KEY"
)

func main() {
	if err := run(os.Args[1:], os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(args []string, stdout io.Writer) error {
	flags := flag.NewFlagSet("sign", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	keygen := flags.Bool("keygen", false, "generate an Ed25519 signing keypair")
	inputPath := flags.String("input", "", "file to sign")
	outputPath := flags.String("output", "", "path to write base64 signature")
	verifyPubPath := flags.String("verify-pub", "", "path to expected base64 public key")
	if err := flags.Parse(args); err != nil {
		return err
	}
	if *keygen {
		return generateKeypair(stdout)
	}
	if *inputPath == "" || *outputPath == "" {
		return errors.New("usage: sign --keygen | sign --input FILE --output SIG [--verify-pub PUBFILE]")
	}
	return signFile(*inputPath, *outputPath, *verifyPubPath, os.Getenv(keyEnvVar))
}

func generateKeypair(stdout io.Writer) error {
	seed := make([]byte, ed25519.SeedSize)
	if _, err := rand.Read(seed); err != nil {
		return fmt.Errorf("read random seed: %w", err)
	}
	privateKey := ed25519.NewKeyFromSeed(seed)
	publicKey := privateKey.Public().(ed25519.PublicKey)
	fmt.Fprintf(stdout, "private_key=%s\n", base64.StdEncoding.EncodeToString(seed))
	fmt.Fprintf(stdout, "public_key=%s\n", base64.StdEncoding.EncodeToString(publicKey))
	return nil
}

func signFile(inputPath, outputPath, verifyPubPath, privateKeyB64 string) error {
	privateKey, err := parsePrivateKey(privateKeyB64)
	if err != nil {
		return err
	}
	publicKey := privateKey.Public().(ed25519.PublicKey)
	if verifyPubPath != "" {
		expected, err := readPublicKey(verifyPubPath)
		if err != nil {
			return err
		}
		if subtle.ConstantTimeCompare(publicKey, expected) != 1 {
			return fmt.Errorf("signing key does not match public key in %s", verifyPubPath)
		}
	}
	data, err := os.ReadFile(inputPath)
	if err != nil {
		return fmt.Errorf("read input %s: %w", inputPath, err)
	}
	if len(data) == 0 {
		return fmt.Errorf("input file %s is empty", inputPath)
	}
	sig := signPayload(privateKey, data)
	encoded := base64.StdEncoding.EncodeToString(sig) + "\n"
	if err := os.WriteFile(outputPath, []byte(encoded), 0o644); err != nil {
		return fmt.Errorf("write signature %s: %w", outputPath, err)
	}
	return nil
}

func signPayload(privateKey ed25519.PrivateKey, data []byte) []byte {
	payload := make([]byte, 0, len(domainPrefix)+len(data))
	payload = append(payload, domainPrefix...)
	payload = append(payload, data...)
	return ed25519.Sign(privateKey, payload)
}

func verifyPayload(publicKey ed25519.PublicKey, data, sig []byte) bool {
	payload := make([]byte, 0, len(domainPrefix)+len(data))
	payload = append(payload, domainPrefix...)
	payload = append(payload, data...)
	return ed25519.Verify(publicKey, payload, sig)
}

func parsePrivateKey(encoded string) (ed25519.PrivateKey, error) {
	trimmed := strings.TrimSpace(encoded)
	if trimmed == "" {
		return nil, fmt.Errorf("%s is empty", keyEnvVar)
	}
	raw, err := base64.StdEncoding.DecodeString(trimmed)
	if err != nil {
		return nil, fmt.Errorf("decode %s: %w", keyEnvVar, err)
	}
	if len(raw) != ed25519.SeedSize {
		return nil, fmt.Errorf("%s must decode to %d bytes, got %d", keyEnvVar, ed25519.SeedSize, len(raw))
	}
	return ed25519.NewKeyFromSeed(raw), nil
}

func readPublicKey(path string) (ed25519.PublicKey, error) {
	rawText, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("read public key %s: %w", path, err)
	}
	trimmed := strings.TrimSpace(string(rawText))
	if trimmed == "" {
		return nil, fmt.Errorf("public key file %s is empty", path)
	}
	raw, err := base64.StdEncoding.DecodeString(trimmed)
	if err != nil {
		return nil, fmt.Errorf("decode public key %s: %w", path, err)
	}
	if len(raw) != ed25519.PublicKeySize {
		return nil, fmt.Errorf("public key must decode to %d bytes, got %d", ed25519.PublicKeySize, len(raw))
	}
	return ed25519.PublicKey(raw), nil
}

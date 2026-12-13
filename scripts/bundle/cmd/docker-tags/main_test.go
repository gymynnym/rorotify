package main

import (
	"strings"
	"testing"
)

func TestFormatOutputs(t *testing.T) {
	out, err := formatOutputs("server-v0.2.0", "Gymynnym")
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{
		"version=v0.2.0\n",
		"image=ghcr.io/gymynnym/rorotify-server\n",
		"ghcr.io/gymynnym/rorotify-server:0.2.0\n",
		"ghcr.io/gymynnym/rorotify-server:v0.2.0\n",
		"ghcr.io/gymynnym/rorotify-server:0.2\n",
		"ghcr.io/gymynnym/rorotify-server:latest\n",
	} {
		if !strings.Contains(out, want) {
			t.Fatalf("missing %q in %q", want, out)
		}
	}

	if _, err := formatOutputs("client-v0.2.0", "gymynnym"); err == nil {
		t.Fatal("expected non-server tag to fail")
	}
}

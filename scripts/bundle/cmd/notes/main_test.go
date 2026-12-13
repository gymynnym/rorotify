package main

import (
	"slices"
	"strings"
	"testing"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/release"
)

func TestReleaseHistory(t *testing.T) {
	published := strings.Fields("v0.1.0 client-v0.9.0 client-v0.10.0 client-v1.0.0-rc.1 server-v2.0.0 server-v2.0.1")
	merged := append([]string{"server-v2.0.2"}, published[:len(published)-1]...)
	for _, tc := range []struct {
		name, previous string
		latest         bool
	}{
		{"client-v1.0.0", "client-v0.10.0", true},
		{"client-v1.0.0-rc.2", "client-v1.0.0-rc.1", false},
		{"client-v0.9.1", "client-v0.9.0", false},
		{"client-v0.2.0", "v0.1.0", false},
		{"server-v3.0.0", "server-v2.0.0", false},
		{"server-v1.0.0", "", false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			tag, err := release.Parse(tc.name)
			if err != nil {
				t.Fatal(err)
			}
			previous, latest := history(tag, published, merged)
			if previous != tc.previous || latest != tc.latest {
				t.Errorf("previous=%q latest=%t", previous, latest)
			}
		})
	}
}

func TestGitLogArgsIncludesAllCommitsWithoutPathFilters(t *testing.T) {
	if got, want := gitLogArgs(""), []string{"log", "--no-merges", "--format=%h %s", "HEAD"}; !slices.Equal(got, want) {
		t.Fatalf("got %v, want %v", got, want)
	}
	if got, want := gitLogArgs("client-v0.1.0"), []string{"log", "--no-merges", "--format=%h %s", "refs/tags/client-v0.1.0..HEAD"}; !slices.Equal(got, want) {
		t.Fatalf("got %v, want %v", got, want)
	}
}

func TestReleaseNotes(t *testing.T) {
	tag := release.Tag{Product: "client", Version: "v2.0.0"}
	body := notes(tag, "org/project", "client-v1.0.0", "abc feat(gam): Add session\ndef fix: Restore session\n123 perf: Load faster\n456 Refactor\n")
	for _, want := range []string{"## Features\n\n- Add session (abc)", "## Bug fixes\n\n- Restore session (def)", "## Performance", "## Other changes", "/v1/connect", "rorotify-client-v2.0.0-<os>-<arch>.zip", "compare/client-v1.0.0...client-v2.0.0"} {
		if !strings.Contains(body, want) {
			t.Errorf("missing %q in %s", want, body)
		}
	}
}

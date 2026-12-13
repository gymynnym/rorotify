package release

import (
	"slices"
	"testing"
)

func TestProductTags(t *testing.T) {
	for _, name := range []string{"client-v0.1.0", "server-v1.0.0-rc.1", "client-v2.0.0-beta.3"} {
		tag, err := Parse(name)
		if err != nil || tag.String() != name || tag.Stem("linux-x64") != "rorotify-"+name+"-linux-x64" {
			t.Errorf("invalid release tag or filename for %q: %v", name, err)
		}
	}
	for _, name := range []string{"v1.0.0", "app-v1.0.0", "server-v1", "server-v1.1",
		"client-v01.0.0", "client-v1.2.3+build", "server-v0.1.0-01", "server-v1.2.3/other", "client-v1.2.3\n"} {
		if _, err := Parse(name); err == nil {
			t.Errorf("accepted invalid tag %q", name)
		}
	}
}

func TestDockerTags(t *testing.T) {
	stable, err := Parse("server-v1.2.3")
	if err != nil {
		t.Fatal(err)
	}
	wantStable := []string{
		"ghcr.io/gymynnym/rorotify-server:1.2.3",
		"ghcr.io/gymynnym/rorotify-server:v1.2.3",
		"ghcr.io/gymynnym/rorotify-server:1.2",
		"ghcr.io/gymynnym/rorotify-server:latest",
	}
	if got := stable.DockerTags("ghcr.io/gymynnym/rorotify-server"); !slices.Equal(got, wantStable) {
		t.Fatalf("got %v, want %v", got, wantStable)
	}

	pre, err := Parse("server-v1.2.3-rc.1")
	if err != nil {
		t.Fatal(err)
	}
	wantPre := []string{
		"ghcr.io/gymynnym/rorotify-server:1.2.3-rc.1",
		"ghcr.io/gymynnym/rorotify-server:v1.2.3-rc.1",
	}
	if got := pre.DockerTags("ghcr.io/gymynnym/rorotify-server"); !slices.Equal(got, wantPre) {
		t.Fatalf("got %v, want %v", got, wantPre)
	}
}

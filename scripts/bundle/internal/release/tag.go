package release

import (
	"fmt"
	"strings"

	"golang.org/x/mod/semver"
)

type Tag struct {
	Product string
	Version string
}

func Parse(name string) (Tag, error) {
	product, version, _ := strings.Cut(name, "-")
	if (product != "client" && product != "server") || !semver.IsValid(version) || semver.Canonical(version) != version {
		return Tag{}, fmt.Errorf("expected client-vX.Y.Z or server-vX.Y.Z with optional prerelease suffix, got %q", name)
	}
	return Tag{product, version}, nil
}

func (t Tag) String() string {
	if t.Version == "" {
		return t.Product
	}
	return t.Product + "-" + t.Version
}

func (t Tag) Stem(target string) string {
	return "rorotify-" + t.String() + "-" + target
}

func (t Tag) DockerTags(image string) []string {
	bare := strings.TrimPrefix(t.Version, "v")
	tags := []string{
		image + ":" + bare,
		image + ":" + t.Version,
	}
	if semver.Prerelease(t.Version) == "" {
		minor := strings.TrimPrefix(semver.MajorMinor(t.Version), "v")
		tags = append(tags, image+":"+minor, image+":latest")
	}
	return tags
}

func NativeTarget(goos, arch string) string {
	if goos == "darwin" {
		goos = "macos"
	}
	if arch == "amd64" {
		arch = "x64"
	}
	return goos + "-" + arch
}

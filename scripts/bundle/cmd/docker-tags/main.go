package main

import (
	"fmt"
	"os"
	"strings"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/release"
)

func main() {
	if len(os.Args) != 3 {
		fmt.Fprintln(os.Stderr, "usage: docker-tags TAG OWNER")
		os.Exit(1)
	}
	output, err := formatOutputs(os.Args[1], os.Args[2])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Print(output)
}

func formatOutputs(tagName, owner string) (string, error) {
	tag, err := release.Parse(tagName)
	if err != nil {
		return "", err
	}
	if tag.Product != "server" {
		return "", fmt.Errorf("expected server release tag, got %q", tagName)
	}
	owner = strings.ToLower(strings.TrimSpace(owner))
	if owner == "" || strings.ContainsAny(owner, " \t\r\n/") {
		return "", fmt.Errorf("invalid repository owner %q", owner)
	}
	image := "ghcr.io/" + owner + "/rorotify-server"
	tags := tag.DockerTags(image)
	var out strings.Builder
	fmt.Fprintf(&out, "version=%s\n", tag.Version)
	fmt.Fprintf(&out, "image=%s\n", image)
	fmt.Fprintf(&out, "tags<<EOF\n%s\nEOF\n", strings.Join(tags, "\n"))
	return out.String(), nil
}

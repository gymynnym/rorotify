package client

import (
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"strings"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/release"
)

func Bundle(root, profile string, tag release.Tag, target string, compress bool) error {
	version, err := cargoVersion(root)
	if err != nil {
		return err
	}
	if tag.Version != "" && tag.Version != "v"+version {
		return fmt.Errorf("tag %s does not match client Cargo version %s", tag, version)
	}
	args := []string{"build", "--locked", "-p", "rorotify"}
	if profile == "release" {
		args = append(args, "--release")
	}
	build := exec.Command("cargo", args...)
	build.Dir, build.Stdout, build.Stderr = root, os.Stdout, os.Stderr
	if err := build.Run(); err != nil {
		return err
	}
	return bundle(root, profile, tag.Stem(target), version, compress)
}

func cargoVersion(root string) (string, error) {
	cmd := exec.Command("cargo", "metadata", "--locked", "--no-deps", "--format-version=1")
	cmd.Dir = root
	cmd.Stderr = os.Stderr
	data, err := cmd.Output()
	if err != nil {
		return "", err
	}
	var metadata struct {
		Packages []struct{ Name, Version string }
	}
	if err := json.Unmarshal(data, &metadata); err != nil {
		return "", err
	}
	for _, pkg := range metadata.Packages {
		if pkg.Name == "rorotify" {
			return pkg.Version, nil
		}
	}
	return "", fmt.Errorf("rorotify package missing from Cargo metadata")
}

func writePlist(src, dst, version string) error {
	template, err := os.ReadFile(src)
	if err != nil {
		return err
	}
	core, _, _ := strings.Cut(version, "-")
	core, _, _ = strings.Cut(core, "+")
	plist := strings.ReplaceAll(string(template), "{{VERSION}}", core)
	return writeFileAtomic(dst, []byte(plist), 0o644)
}

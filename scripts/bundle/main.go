package main

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"runtime"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/client"
	"github.com/gymynnym/rorotify/scripts/bundle/internal/release"
)

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run() error {
	product := flag.String("product", "client", "Product to package (client)")
	profile := flag.String("profile", "debug", "Build profile under target/")
	compress := flag.Bool("archive", false, "Also compress the client bundle")
	version := flag.String("version", "", "Full product release tag")
	native := release.NativeTarget(runtime.GOOS, runtime.GOARCH)
	target := flag.String("target", "", "Target platform (must match the host for client bundles)")
	flag.Parse()

	if *profile != "debug" && *profile != "release" {
		return fmt.Errorf("invalid build profile %q", *profile)
	}
	root, err := repoRoot()
	if err != nil {
		return err
	}
	tag := release.Tag{Product: *product}
	if *version != "" {
		tag, err = release.Parse(*version)
		if err != nil {
			return err
		}
		if tag.Product != *product {
			return fmt.Errorf("tag %q does not match product %q", *version, *product)
		}
	}
	switch *product {
	case "client":
		if *target != "" && *target != native {
			return fmt.Errorf("client bundles must target %s on this host", native)
		}
		return client.Bundle(root, *profile, tag, native, *compress)
	default:
		return fmt.Errorf("unsupported product %q (server releases are packaged via apps/server/Dockerfile)", *product)
	}
}

func repoRoot() (string, error) {
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for {
		if _, err := os.Stat(filepath.Join(dir, "Cargo.toml")); err == nil {
			return dir, nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", fmt.Errorf("repository root (Cargo.toml) not found")
		}
		dir = parent
	}
}

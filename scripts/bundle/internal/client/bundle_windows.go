package client

import (
	"fmt"
	"os"
	"path/filepath"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/archive"
)

func bundle(root, profile, stem, version string, compress bool) error {
	binarySrc := filepath.Join(root, "target", profile, "rorotify.exe")
	bundleDir := filepath.Join(root, "target", profile, stem)

	if err := os.MkdirAll(bundleDir, 0o755); err != nil {
		return err
	}
	if err := copyFontLicense(root, bundleDir); err != nil {
		return err
	}
	if err := copyFileAtomic(binarySrc, filepath.Join(bundleDir, "rorotify.exe"), 0o755); err != nil {
		return err
	}
	fmt.Printf("Created app bundle: %s\n", bundleDir)

	if compress {
		archivePath := bundleDir + ".zip"
		if err := archive.Zip(bundleDir, archivePath); err != nil {
			return err
		}
		fmt.Printf("Created release archive: %s\n", archivePath)
	}
	return nil
}

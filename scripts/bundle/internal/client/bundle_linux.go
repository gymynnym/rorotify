package client

import (
	"fmt"
	"os"
	"path/filepath"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/archive"
)

const linuxDesktopEntry = `[Desktop Entry]
Type=Application
Name=Rorotify
Comment=Native Spotify client
Exec=rorotify %u
Icon=rorotify
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=x-scheme-handler/rorotify;
`

func bundle(root, profile, stem, version string, compress bool) error {
	binarySrc := filepath.Join(root, "target", profile, "rorotify")
	iconSrc := filepath.Join(root, "assets", "brand", "rorotify.svg")
	bundleDir := filepath.Join(root, "target", profile, stem)
	appsDir := filepath.Join(bundleDir, "share", "applications")
	iconsDir := filepath.Join(bundleDir, "share", "icons", "hicolor", "scalable", "apps")

	if err := os.MkdirAll(appsDir, 0o755); err != nil {
		return err
	}
	if err := os.MkdirAll(iconsDir, 0o755); err != nil {
		return err
	}
	if err := copyFontLicense(root, bundleDir); err != nil {
		return err
	}
	if err := copyFileAtomic(binarySrc, filepath.Join(bundleDir, "rorotify"), 0o755); err != nil {
		return err
	}
	if err := writeFileAtomic(filepath.Join(appsDir, "rorotify.desktop"), []byte(linuxDesktopEntry), 0o644); err != nil {
		return err
	}
	if err := copyFileAtomic(iconSrc, filepath.Join(iconsDir, "rorotify.svg"), 0o644); err != nil {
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

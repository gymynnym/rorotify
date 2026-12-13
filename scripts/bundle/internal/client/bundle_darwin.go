package client

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"time"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/archive"
)

func bundle(root, profile, stem, version string, compress bool) error {
	binarySrc := filepath.Join(root, "target", profile, "rorotify")
	plistSrc := filepath.Join(root, "apps", "client", "Info.plist")
	iconSrc := filepath.Join(root, "assets", "brand", "rorotify.icon")

	appDir := filepath.Join(root, "target", profile, "rorotify.app")
	contentsDir := filepath.Join(appDir, "Contents")
	macOSDir := filepath.Join(contentsDir, "MacOS")
	resourcesDir := filepath.Join(contentsDir, "Resources")

	if err := os.MkdirAll(macOSDir, 0o755); err != nil {
		return err
	}
	if err := os.MkdirAll(resourcesDir, 0o755); err != nil {
		return err
	}
	if err := copyFontLicense(root, resourcesDir); err != nil {
		return err
	}
	if err := copyFileAtomic(binarySrc, filepath.Join(macOSDir, "rorotify"), 0o755); err != nil {
		return err
	}
	if err := writePlist(plistSrc, filepath.Join(contentsDir, "Info.plist"), version); err != nil {
		return err
	}
	if err := compileMacIcon(iconSrc, resourcesDir); err != nil {
		return err
	}
	now := time.Now()
	_ = os.Chtimes(appDir, now, now)
	fmt.Printf("Created app bundle: %s\n", appDir)

	if compress {
		archivePath := filepath.Join(root, "target", profile, stem+".zip")
		fontLicense := filepath.Join(root, "assets", "fonts", "ibm-plex", "LICENSE.txt")
		if err := archive.ZipEntries(
			archivePath,
			archive.Entry{Source: appDir, Name: "rorotify.app"},
			archive.Entry{Source: fontLicense, Name: "IBM-Plex-LICENSE.txt"},
		); err != nil {
			return err
		}
		fmt.Printf("Created release archive: %s\n", archivePath)
	}
	return nil
}

func compileMacIcon(iconSrc, resourcesDir string) error {
	if _, err := os.Stat(iconSrc); err != nil {
		return nil
	}
	actool, err := exec.LookPath("actool")
	if err != nil {
		fallback := filepath.Join(filepath.Dir(iconSrc), "rorotify.icns")
		if _, statErr := os.Stat(fallback); statErr == nil {
			return copyFileAtomic(fallback, filepath.Join(resourcesDir, "rorotify.icns"), 0o644)
		}
		return nil
	}
	partialPlist := filepath.Join(os.TempDir(), "rorotify-actool-partial.plist")
	defer os.Remove(partialPlist)
	cmd := exec.Command(
		actool,
		"--compile", resourcesDir,
		"--app-icon", "rorotify",
		"--output-partial-info-plist", partialPlist,
		"--platform", "macosx",
		"--minimum-deployment-target", "11.0",
		"--enable-on-demand-resources", "NO",
		iconSrc,
	)
	output, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("actool failed: %w\n%s", err, string(output))
	}
	return nil
}

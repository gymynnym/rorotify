package client

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestPlistUsesNumericPackageVersion(t *testing.T) {
	src := filepath.Join("..", "..", "..", "..", "apps", "client", "Info.plist")
	dst := filepath.Join(t.TempDir(), "Info.plist")
	if err := writePlist(src, dst, "2.1.0-rc.3"); err != nil {
		t.Fatal(err)
	}
	plist, err := os.ReadFile(dst)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Count(string(plist), "<string>2.1.0</string>") != 2 || strings.Contains(string(plist), "{{VERSION}}") {
		t.Fatal("expected both macOS version fields to contain the numeric release version")
	}
}

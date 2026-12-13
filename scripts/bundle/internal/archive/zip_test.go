package archive

import (
	"archive/zip"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"testing"
)

func TestZipPlacesDirectoryContentsAtArchiveRoot(t *testing.T) {
	src := filepath.Join(t.TempDir(), "rorotify-client-v0.1.0-windows-x64")
	if err := os.MkdirAll(src, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(src, "IBM-Plex-LICENSE.txt"), []byte("license"), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(src, "rorotify.exe"), []byte("binary"), 0o755); err != nil {
		t.Fatal(err)
	}

	archivePath := filepath.Join(t.TempDir(), "client.zip")
	if err := Zip(src, archivePath); err != nil {
		t.Fatal(err)
	}

	reader, err := zip.OpenReader(archivePath)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = reader.Close() }()

	var names []string
	for _, file := range reader.File {
		names = append(names, file.Name)
		if runtime.GOOS != "windows" && file.Name == "rorotify.exe" && file.Mode()&0o111 == 0 {
			t.Fatalf("expected executable mode on %s, got %v", file.Name, file.Mode())
		}
	}
	slices.Sort(names)
	want := []string{"IBM-Plex-LICENSE.txt", "rorotify.exe"}
	if !slices.Equal(names, want) {
		t.Fatalf("got entries %v, want %v", names, want)
	}
}

func TestZipEntriesPlacesNamedDirectoryAndFileAtRoot(t *testing.T) {
	root := t.TempDir()
	appDir := filepath.Join(root, "rorotify.app")
	macOSDir := filepath.Join(appDir, "Contents", "MacOS")
	if err := os.MkdirAll(macOSDir, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(macOSDir, "rorotify"), []byte("binary"), 0o755); err != nil {
		t.Fatal(err)
	}
	license := filepath.Join(root, "LICENSE.txt")
	if err := os.WriteFile(license, []byte("license"), 0o644); err != nil {
		t.Fatal(err)
	}

	archivePath := filepath.Join(t.TempDir(), "macos.zip")
	if err := ZipEntries(
		archivePath,
		Entry{Source: appDir, Name: "rorotify.app"},
		Entry{Source: license, Name: "IBM-Plex-LICENSE.txt"},
	); err != nil {
		t.Fatal(err)
	}

	reader, err := zip.OpenReader(archivePath)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = reader.Close() }()

	var names []string
	for _, file := range reader.File {
		names = append(names, file.Name)
	}
	slices.Sort(names)
	want := []string{"IBM-Plex-LICENSE.txt", "rorotify.app/Contents/MacOS/rorotify"}
	if !slices.Equal(names, want) {
		t.Fatalf("got entries %v, want %v", names, want)
	}
}

package archive

import (
	"archive/zip"
	"errors"
	"io"
	"io/fs"
	"os"
	"path/filepath"
)

type Entry struct {
	Source string
	Name   string
}

func Zip(srcDir, archivePath string) error {
	return ZipEntries(archivePath, Entry{Source: srcDir})
}

func ZipEntries(archivePath string, entries ...Entry) (err error) {
	out, err := os.Create(archivePath)
	if err != nil {
		return err
	}
	defer func() { err = errors.Join(err, out.Close()) }()

	zw := zip.NewWriter(out)
	defer func() { err = errors.Join(err, zw.Close()) }()

	for _, entry := range entries {
		if err := addEntry(zw, entry); err != nil {
			return err
		}
	}
	return nil
}

func addEntry(zw *zip.Writer, entry Entry) error {
	info, err := os.Stat(entry.Source)
	if err != nil {
		return err
	}
	if !info.IsDir() {
		name := entry.Name
		if name == "" {
			name = filepath.Base(entry.Source)
		}
		return writeZipFile(zw, entry.Source, filepath.ToSlash(name), info)
	}
	return filepath.WalkDir(entry.Source, func(path string, dirEntry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if dirEntry.IsDir() {
			return nil
		}
		fileInfo, err := dirEntry.Info()
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(entry.Source, path)
		if err != nil {
			return err
		}
		name := filepath.ToSlash(rel)
		if entry.Name != "" {
			name = filepath.ToSlash(filepath.Join(entry.Name, rel))
		}
		return writeZipFile(zw, path, name, fileInfo)
	})
}

func writeZipFile(zw *zip.Writer, path, name string, info fs.FileInfo) error {
	header, err := zip.FileInfoHeader(info)
	if err != nil {
		return err
	}
	header.Name = name
	header.Method = zip.Deflate
	writer, err := zw.CreateHeader(header)
	if err != nil {
		return err
	}
	file, err := os.Open(path)
	if err != nil {
		return err
	}
	defer func() { _ = file.Close() }()
	_, err = io.Copy(writer, file)
	return err
}

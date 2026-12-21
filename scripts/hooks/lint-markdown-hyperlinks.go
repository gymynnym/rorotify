package main

import (
	"bytes"
	"fmt"
	"html"
	"io"
	"net/mail"
	"net/netip"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"unicode"

	"github.com/yuin/goldmark"
	"github.com/yuin/goldmark/extension"
	renderer "github.com/yuin/goldmark/renderer/html"
	"github.com/yuin/goldmark/text"
	htmlparser "golang.org/x/net/html"
)

type document struct {
	links   []string
	anchors map[string]bool
	issues  []string
}

type headingIDs map[string]bool

func (ids headingIDs) generate(value string) string {
	heading := strings.ToLower(strings.TrimSpace(html.UnescapeString(value)))
	slug := strings.Map(func(character rune) rune {
		switch {
		case unicode.IsSpace(character):
			return '-'
		case unicode.IsLetter(character), unicode.IsNumber(character), unicode.IsMark(character), character == '-', character == '_':
			return character
		default:
			return -1
		}
	}, heading)
	id := slug
	for suffix := 1; ids[id]; suffix++ {
		id = fmt.Sprintf("%s-%d", slug, suffix)
	}
	ids[id] = true
	return id
}

var githubMarkdown = goldmark.New(
	goldmark.WithExtensions(extension.GFM),
	goldmark.WithRendererOptions(renderer.WithUnsafe()),
)

func parseMarkdown(source []byte) (document, error) {
	root := githubMarkdown.Parser().Parse(text.NewReader(source))
	var rendered bytes.Buffer
	if err := githubMarkdown.Renderer().Render(&rendered, source, root); err != nil {
		return document{}, err
	}
	doc, err := parseHTML(&rendered, true)
	if err != nil {
		return document{}, err
	}
	doc.issues = unrenderedDelimiters(root, source)
	return doc, nil
}

func nodeText(node *htmlparser.Node) string {
	if node.Type == htmlparser.TextNode {
		return node.Data
	}
	var text strings.Builder
	for child := node.FirstChild; child != nil; child = child.NextSibling {
		text.WriteString(nodeText(child))
	}
	return text.String()
}

func parseHTML(reader io.Reader, markdown bool) (document, error) {
	root, err := htmlparser.Parse(reader)
	if err != nil {
		return document{}, err
	}
	result := document{anchors: map[string]bool{}}
	ids := headingIDs{}
	var visit func(*htmlparser.Node)
	visit = func(node *htmlparser.Node) {
		if node.Type == htmlparser.ElementNode {
			if markdown && len(node.Data) == 2 && node.Data[0] == 'h' && node.Data[1] >= '1' && node.Data[1] <= '6' {
				result.anchors[ids.generate(nodeText(node))] = true
			}
			for _, attribute := range node.Attr {
				switch {
				case attribute.Key == "id", node.Data == "a" && attribute.Key == "name":
					result.anchors[attribute.Val] = true
				case node.Data == "a" && attribute.Key == "href", node.Data == "img" && attribute.Key == "src":
					result.links = append(result.links, attribute.Val)
				}
			}
		}
		for child := node.FirstChild; child != nil; child = child.NextSibling {
			visit(child)
		}
	}
	visit(root)
	return result, nil
}

type documentCache struct {
	mu      sync.Mutex
	loaders map[string]func() (document, error)
}

func newDocumentCache() *documentCache {
	return &documentCache{loaders: make(map[string]func() (document, error))}
}

func (cache *documentCache) load(path string) (document, error) {
	cache.mu.Lock()
	load := cache.loaders[path]
	if load == nil {
		load = sync.OnceValues(func() (document, error) {
			return readDocument(path)
		})
		cache.loaders[path] = load
	}
	cache.mu.Unlock()
	return load()
}

func readDocument(path string) (document, error) {
	content, err := os.ReadFile(path)
	if err != nil {
		return document{}, err
	}
	switch strings.ToLower(filepath.Ext(path)) {
	case ".md", ".markdown":
		return parseMarkdown(content)
	case ".html", ".htm":
		return parseHTML(bytes.NewReader(content), false)
	default:
		return document{}, fmt.Errorf("cannot validate an anchor in this file type")
	}
}

func checkLocal(root, source string, target *url.URL, documents *documentCache) error {
	path := source
	if target.Path != "" {
		path = filepath.Join(filepath.Dir(source), filepath.FromSlash(target.Path))
		if strings.HasPrefix(target.Path, "/") {
			path = filepath.Join(root, filepath.FromSlash(strings.TrimPrefix(target.Path, "/")))
		}
	}
	relative, err := filepath.Rel(root, path)
	if err != nil || relative == ".." || strings.HasPrefix(relative, ".."+string(filepath.Separator)) {
		return fmt.Errorf("target path points outside the repository")
	}
	info, err := os.Stat(path)
	if err != nil {
		return fmt.Errorf("failed to resolve target path: %w", err)
	}
	if target.Fragment == "" {
		return nil
	}
	if info.IsDir() {
		return fmt.Errorf("cannot validate an anchor in a directory")
	}
	doc, err := documents.load(path)
	if err != nil {
		return err
	}
	if !doc.anchors[target.Fragment] {
		return fmt.Errorf("anchor #%s does not exist", target.Fragment)
	}
	return nil
}

func checkExternal(target *url.URL) error {
	if _, err := url.ParseRequestURI(target.String()); err != nil {
		return fmt.Errorf("invalid URL format: %w", err)
	}
	scheme := strings.ToLower(target.Scheme)
	if scheme == "mailto" {
		_, err := mail.ParseAddressList(target.Opaque)
		return err
	}
	if target.Host == "" {
		if scheme == "http" || scheme == "https" || target.Opaque == "" && target.Path == "" {
			return fmt.Errorf("URL target is missing")
		}
		return nil
	}
	host := target.Hostname()
	if host == "" {
		return fmt.Errorf("URL host is missing")
	}
	if port := target.Port(); port != "" {
		number, err := strconv.ParseUint(port, 10, 16)
		if err != nil || number == 0 {
			return fmt.Errorf("invalid URL port")
		}
	} else if strings.HasSuffix(target.Host, ":") {
		return fmt.Errorf("URL port is missing")
	}
	if _, err := netip.ParseAddr(host); err == nil {
		return nil
	}
	if len(host) > 253 {
		return fmt.Errorf("URL host is too long")
	}
	for _, label := range strings.Split(strings.TrimSuffix(host, "."), ".") {
		if label == "" || len(label) > 63 || strings.HasPrefix(label, "-") || strings.HasSuffix(label, "-") {
			return fmt.Errorf("invalid URL host")
		}
		for _, character := range label {
			if !unicode.IsLetter(character) && !unicode.IsNumber(character) && !unicode.IsMark(character) && character != '-' {
				return fmt.Errorf("URL host contains invalid characters")
			}
		}
	}
	return nil
}

func checkMarkdownHyperlinks(root string) error {
	paths, err := repositoryFiles(root, "validation", func(name string) bool {
		ext := strings.ToLower(filepath.Ext(name))
		return ext == ".md" || ext == ".markdown"
	})
	if err != nil {
		return err
	}
	documents := newDocumentCache()
	failures, err := checkFiles(paths, func(rel string) ([]string, error) {
		source := filepath.FromSlash(rel)
		path := filepath.Join(root, source)
		doc, err := documents.load(path)
		if os.IsNotExist(err) {
			return nil, nil
		}
		if err != nil {
			return nil, err
		}
		var failures []string
		for _, issue := range doc.issues {
			failures = append(failures, source+":"+issue)
		}
		for _, destination := range doc.links {
			target, err := url.Parse(destination)
			if err == nil && target.Scheme == "" && target.Host != "" {
				target.Scheme = "https"
			}
			if err == nil {
				switch strings.ToLower(target.Scheme) {
				case "":
					err = checkLocal(root, path, target, documents)
				default:
					err = checkExternal(target)
				}
			}
			if err != nil {
				failures = append(failures, fmt.Sprintf("%s → %s: %v", source, destination, err))
			}
		}
		return failures, nil
	})
	if err != nil {
		return err
	}
	if len(failures) > 0 {
		return fmt.Errorf("Markdown validation failed\n%s", strings.Join(failures, "\n"))
	}
	return nil
}

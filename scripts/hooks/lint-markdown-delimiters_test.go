package main

import (
	"strings"
	"testing"
)

func TestUnrenderedDelimiters(t *testing.T) {
	for _, test := range []struct {
		name   string
		source string
	}{
		{"bold link before particle", "**[TOML](config.md)**\uc744"},
		{"Japanese link", "**[\u8a2d\u5b9a](config.md)**\u3092"},
		{"Japanese opening quotes", "\u306f*\u300cVim\u300d*"},
		{"Chinese fullwidth parentheses", "**\u8bbe\u7f6e\uff08TOML\uff09**\u7684"},
		{"Chinese inline code", "\u7528**`config`**\u8bbe\u7f6e"},
		{"italic link before particle", "*[Vim](keys.md)*\ub85c"},
		{"bold code before particle", "**`config`**\uc740"},
		{"closing parenthesis", "**\uc124\uc815(TOML)**\uc744"},
		{"opening parenthesis", "\ubb38\uc7a5**(TOML)**"},
		{"punctuation", "**100%**\ub85c"},
		{"underscore", "_[link](p)_\uc774"},
		{"double underscore", "__\uc124\uc815__\uc740"},
		{"strikethrough", "~~[link](p)~~\uc744"},
		{"unclosed emphasis", "Use *emphasis"},
		{"unclosed code", "Run `mise run lint"},
		{"mismatched backticks", "``config`\uc5d0"},
		{"extra asterisk", "**word*"},
		{"extra closing asterisk", "*word**"},
		{"table cell", "| name |\n| --- |\n| *[link](p)*\ub294 |"},
	} {
		t.Run(test.name, func(t *testing.T) {
			doc, err := parseMarkdown([]byte(test.source))
			if err != nil {
				t.Fatal(err)
			}
			if len(doc.issues) == 0 {
				t.Errorf("missing delimiter issue for %q", test.source)
			}
		})
	}
}

func TestValidInlineFormatting(t *testing.T) {
	for _, source := range []string{
		"**GPUI**\ub85c *\uac15\uc870*\ub97c `code`\ub97c",
		"[**TOML**](config.md)\uc744 [*Vim*](keys.md)\ub85c",
		"[**\u8a2d\u5b9a**](config.md)\u3092 `code`\u3067",
		"\u7528**Vim**\u7f16\u8f91\u3002**[\u8bbe\u7f6e](config.md)**\u3002",
		"**[link](config.md)** and **(note)**.",
		"__strong__ _emphasis_ ***nested*** ~~removed~~",
		"\\*literal\\* \\_name\\_ \\`literal\\` \\~\\~literal\\~\\~",
		"`**[link](config.md)**\uc744` and ``a ` b``",
		"```md\n**[link](p)**\ub294\n`unclosed\n```",
		"    `unclosed *word",
		"<!-- **[link](p)**\ub294 -->",
		"1 * 2 = 2, 3*4, foo_bar_baz, *.md, src/**/*.go",
		"[guide](https://example.org/foo_bar?x=*)",
		"* item\n* item\n\n***",
	} {
		doc, err := parseMarkdown([]byte(source))
		if err != nil {
			t.Fatal(err)
		}
		if len(doc.issues) != 0 {
			t.Errorf("unexpected issues for %q: %v", source, doc.issues)
		}
	}
}

func TestDelimiterLocation(t *testing.T) {
	doc, err := parseMarkdown([]byte("# Header\r\n\r\n\ud55c\uae00 **[x](a)**\ub294"))
	if err != nil {
		t.Fatal(err)
	}
	if len(doc.issues) != 1 || !strings.HasPrefix(doc.issues[0], "3:12:") {
		t.Fatalf("expected a single issue at line 3, column 12: %v", doc.issues)
	}
}

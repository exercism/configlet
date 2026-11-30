package lint

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/exercism/configlet/internal/jsonfile"
)

const validUUID = "01234567-9012-4567-9012-456789012345"

func TestIsUUIDv4Valid(t *testing.T) {
	for _, s := range []string{validUUID, "abcdefab-abcd-4bcd-abcd-abcdefabcdef",
		"9a572704-80a0-4bf4-9aa6-97e4bf8133b4", "e6d19ba9-ba9c-4779-89d7-f6502c2a7e9c",
		"5d6af41f-45f8-4549-9a07-f496e39f1b53", "f9640d96-8794-49ab-8b27-9d2126ed8b5e",
		"07900fee-94d0-4c48-9969-ae4926f9842d", "aa023537-d021-4ee7-85ab-eae4a367ba62",
		"f21d1b67-3e10-4c29-9552-a881ef4401b8", "b6a419c1-0c51-46c2-91d5-707a847a46a9",
		"fe0bcef1-8f56-4a1e-a375-aeda6f8fb3bc", "418e92a8-ade5-4417-bc72-8e3709d1499c"} {
		if !IsUUIDv4(s) {
			t.Errorf("IsUUIDv4(%q) = false", s)
		}
	}
}

func TestIsUUIDv4Invalid(t *testing.T) {
	var hyphens, hexes []int
	for i, c := range validUUID {
		if c == '-' {
			hyphens = append(hyphens, i)
		} else {
			hexes = append(hexes, i)
		}
	}
	replace := func(s string, i int, c byte) string { return s[:i] + string(c) + s[i+1:] }
	invalid := []string{
		"00000000-0000-0000-0000-000000000000", // The nil UUID
		"2ad51c8c-4a93-11eb-b378-0242ac130002", // A version 1 UUID
		"01234567901245679012456789012345",     // Without hyphens
		"", validUUID[:35], validUUID + "6", validUUID + validUUID,
	}
	allHyphensReplaced := validUUID
	for _, i := range hyphens {
		c := byte(i%10 + '0')
		allHyphensReplaced = replace(allHyphensReplaced, i, c)
		invalid = append(invalid, replace(validUUID, i, c))
		for _, j := range hexes {
			invalid = append(invalid, replace(replace(validUUID, i, c), j, '-'))
		}
	}
	invalid = append(invalid, allHyphensReplaced)
	for _, i := range hexes {
		invalid = append(invalid, replace(validUUID, i, "ABCDEF"[i%6]), replace(validUUID, i, '-'))
	}
	for i := range validUUID {
		invalid = append(invalid, replace(validUUID, i, byte(i%10+'g')))
	}
	for _, s := range invalid {
		if IsUUIDv4(s) {
			t.Errorf("IsUUIDv4(%q) = true", s)
		}
	}
	for _, c := range "0123456789abcdef" {
		if got, want := IsUUIDv4(replace(validUUID, 14, byte(c))), c == '4'; got != want {
			t.Errorf("version character %c: IsUUIDv4 = %t", c, got)
		}
		if got, want := IsUUIDv4(replace(validUUID, 19, byte(c))), strings.ContainsRune("89ab", c); got != want {
			t.Errorf("variant character %c: IsUUIDv4 = %t", c, got)
		}
	}
}

func TestPlaceholders(t *testing.T) {
	for _, s := range []string{"", "foo", "foo%", "%foo", "{foo", "foo}", "%{foo", "%foo}", "{foo}",
		"%foo{bar", "%foo{bar}", "%}foo{", "{%foo}"} {
		if got := Placeholders(s); len(got) != 0 {
			t.Errorf("Placeholders(%q) = %q, want none", s, got)
		}
	}
	for s, want := range map[string][]string{
		"%{}": {""}, "%{f}": {"f"}, "%{foo}": {"foo"}, "prefix%{foo}": {"foo"}, "%{foo}suffix": {"foo"},
		"prefix%{foo}suffix": {"foo"}, "prefix%%{foo}suffix": {"foo"}, "pre%fix%{foo}suffix": {"foo"},
		"pre%}fix%{foo}suffix": {"foo"}, "prefix%{foo}s}uffix": {"foo"},
		"prefix%{foo}bar%{foo}suffix": {"foo", "foo"}, "prefix%{foo}bar%{baz}suffix": {"foo", "baz"},
		"prefix%{foo}%{bar}%{baz}suffix": {"foo", "bar", "baz"},
	} {
		if got := Placeholders(s); !slices.Equal(got, want) {
			t.Errorf("Placeholders(%q) = %q, want %q", s, got, want)
		}
	}
}

func TestIsFilesPattern(t *testing.T) {
	for _, s := range []string{"", " ", "%{unknown_slug}suffix", "prefix%{unknown_slug}suffix",
		"prefix%{unknown_slug}", "%{unknown_slug}", "%{ssnake_slug}", "%{snake_slugg}",
		"somedir/%{snake_slug}/%{unknown_slug}.suffix"} {
		if IsFilesPattern(s) {
			t.Errorf("IsFilesPattern(%q) = true", s)
		}
	}
	for _, s := range []string{"somefile", "somefile.go", "%{kebab_slug}.js", "foo%{snake_slug}bar",
		"foobar%{camel_slug}", "%{pascal_slug}", "somedir/%{pascal_slug}", "somedir/%{pascal_slug}.suffix",
		"somedir/%{pascal_slug}/filename.suffix", "somedir/%{pascal_slug}/%{pascal_slug}.suffix",
		"somedir/%{pascal_slug}/%{snake_slug}.suffix", "%{pascal_slug}/filename.suffix"} {
		if !IsFilesPattern(s) {
			t.Errorf("IsFilesPattern(%q) = false", s)
		}
	}
}

func TestCountLines(t *testing.T) {
	for s, want := range map[string]int{"": 0, "a": 1, "a\n": 1, "foo\n": 1, "foo\nb": 2, "foo\nbar": 2,
		"foo\nbar\n": 2, "foo\nbar\nfoo": 3} {
		if got := countLines(s, ".articles"); got != want {
			t.Errorf("countLines(%q) = %d, want %d", s, got, want)
		}
	}
	fence := "```nim\necho \"foo\"\n```"
	for _, c := range []struct {
		s                  string
		articles, approach int
	}{
		{fence, 1, 3},
		{fence + "\n\nSome content.\n", 3, 5},
		{"# Some header\n\nSome content.\n\n" + fence + "\n", 5, 7},
		{"# Some header\n\nSome content.\n\n" + fence + "\n\nSome content.\n", 7, 9},
	} {
		if got := countLines(c.s, ".articles"); got != c.articles {
			t.Errorf("countLines(%q, articles) = %d, want %d", c.s, got, c.articles)
		}
		if got := countLines(c.s, ".approaches"); got != c.approach {
			t.Errorf("countLines(%q, approaches) = %d, want %d", c.s, got, c.approach)
		}
	}
}

func TestProblemSpecificationsSlug(t *testing.T) {
	exercise := func(uuid, specSlug string) map[string]any {
		data := `{"slug": "binary-chop", "name": "Binary Search", "uuid": "` + uuid +
			`", "practices": [], "prerequisites": [], "difficulty": 3`
		if specSlug != "" {
			data += `, "problem_specifications_slug": "` + specSlug + `"`
		}
		n, err := jsonfile.Parse([]byte(data + "}"))
		if err != nil {
			t.Fatal(err)
		}
		return n.(map[string]any)
	}
	// Each exercise needs its own UUID, because UUIDs must be unique on a track.
	if !isValidPracticeExercise(exercise("11111111-1111-4111-8111-111111111111", "binary-search"), "practice", "config.json") {
		t.Error("a kebab-case slug is rejected")
	}
	if !isValidPracticeExercise(exercise("22222222-2222-4222-8222-222222222222", ""), "practice", "config.json") {
		t.Error("an omitted slug is rejected")
	}
	if isValidPracticeExercise(exercise("33333333-3333-4333-8333-333333333333", "Binary_Search"), "practice", "config.json") {
		t.Error("a slug that is not kebab-case is accepted")
	}
	wrongType := exercise("44444444-4444-4444-8444-444444444444", "")
	wrongType["problem_specifications_slug"] = json.Number("42")
	if isValidPracticeExercise(wrongType, "practice", "config.json") {
		t.Error("a slug of the wrong type is accepted")
	}
}

func TestTrackDocsExist(t *testing.T) {
	everyTrack := []string{"ABOUT.md", "INSTALLATION.md", "LEARNING.md", "RESOURCES.md", "SNIPPET.txt", "TESTS.md"}
	const active, inactive = `{"slug": "foo", "active": true}`, `{"slug": "foo", "active": false}`
	setup := func(config string, docs ...string) string {
		dir := t.TempDir()
		os.MkdirAll(filepath.Join(dir, "docs"), 0o755)
		os.WriteFile(filepath.Join(dir, "config.json"), []byte(config), 0o644)
		for _, doc := range docs {
			os.WriteFile(filepath.Join(dir, "docs", doc), nil, 0o644)
		}
		return dir
	}
	for _, c := range []struct {
		name string
		dir  string
		want bool
	}{
		{"active track with every doc", setup(active, append(everyTrack, "SIGN_UP_SNIPPET.txt")...), true},
		{"active track without SIGN_UP_SNIPPET.txt", setup(active, everyTrack...), false},
		{"inactive track without SIGN_UP_SNIPPET.txt", setup(inactive, everyTrack...), true},
		{"track without an active key", setup(`{"slug": "foo"}`, everyTrack...), true},
		{"track with an invalid config.json", setup("{", everyTrack...), true},
		{"active track without SNIPPET.txt", setup(active, "ABOUT.md", "INSTALLATION.md", "LEARNING.md",
			"RESOURCES.md", "TESTS.md", "SIGN_UP_SNIPPET.txt"), false},
	} {
		if got := trackDocsExist(c.dir); got != c.want {
			t.Errorf("%s: trackDocsExist = %t, want %t", c.name, got, c.want)
		}
	}
	noDocs := setup(active)
	os.RemoveAll(filepath.Join(noDocs, "docs"))
	if trackDocsExist(noDocs) {
		t.Error("active track without a docs directory: trackDocsExist = true")
	}
}

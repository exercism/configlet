package main

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/jsonv"
	"github.com/exercism/configlet/internal/paths"
)

// The exercises with an unformatted .meta/config.json in the elixir track at
// the commit used below.
var unformattedConcept = strings.Fields(`basketball-website bird-count boutique-inventory boutique-suggestions bread-and-potions
captains-log chessboard city-office community-garden date-parser dna-encoding file-sniffer
freelancer-rates german-sysadmin guessing-game high-school-sweetheart high-score
kitchen-calculator language-list lasagna library-fees log-level lucas-numbers
mensch-aergere-dich-nicht name-badge need-for-speed new-passport newsletter pacman-rules
remote-control-car rpg-character-sheet rpn-calculator rpn-calculator-inspection
rpn-calculator-output secrets stack-underflow take-a-number top-secret wine-cellar`)

var unformattedPractice = strings.Fields(`accumulate acronym affine-cipher all-your-base allergies alphametics anagram
armstrong-numbers atbash-cipher bank-account beer-song binary-search binary-search-tree
bob book-store bowling change circular-buffer clock collatz-conjecture complex-numbers
connect crypto-square custom-set darts diamond difference-of-squares diffie-hellman
dnd-character dominoes dot-dsl etl flatten-array food-chain forth gigasecond go-counting
grade-school grains grep hamming hello-world house isbn-verifier isogram
kindergarten-garden knapsack largest-series-product leap list-ops luhn markdown
matching-brackets matrix meetup minesweeper nth-prime nucleotide-count ocr-numbers
palindrome-products pangram parallel-letter-frequency pascals-triangle perfect-numbers
phone-number pig-latin poker pov prime-factors protein-translation proverb
pythagorean-triplet queen-attack rail-fence-cipher raindrops rational-numbers react
rectangles resistor-color resistor-color-duo resistor-color-trio rna-transcription
robot-simulator roman-numerals rotational-cipher run-length-encoding saddle-points
satellite say scale-generator scrabble-score secret-handshake series sgf-parsing sieve
simple-cipher simple-linked-list space-age spiral-matrix square-root strain sublist
sum-of-multiples tournament transpose triangle twelve-days two-bucket two-fer
variable-length-quantity word-count word-search wordy yacht zebra-puzzle zipper`)

func TestFmt(t *testing.T) {
	formattedDir := filepath.Join(reposDir, "nim")
	setupRepo(t, "nim", formattedDir, "ea91acb3edb6c7bc05dd3b050c0a566be6c3329e") // 2022-01-22
	unformattedDir := filepath.Join(reposDir, "elixir")
	setupRepo(t, "elixir", unformattedDir, "07448c4f870c15f8191196a2b01e8bf09708b8ce") // 2022-01-11

	fmtUnformatted := "-t " + unformattedDir + " fmt"
	fmtFormatted := "-t " + formattedDir + " fmt"
	header := lines("Found 39 Concept Exercises and 118 Practice Exercises in "+filepath.Join(unformattedDir, "config.json"),
		"Looking for exercises that lack a formatted '.meta/config.json', '.approaches/config.json'",
		"or '.articles/config.json' file...")
	notFormatted := func(kind, slug string) string {
		return "Not formatted: " + filepath.Join("exercises", kind, slug, ".meta", "config.json") + "\n"
	}
	bobPath := filepath.Join("exercises", "practice", "bob", ".meta", "config.json")
	const bobDiff = `--- exercises/practice/bob/.meta/config.json
+++ exercises/practice/bob/.meta/config.json
-  "blurb": "Bob is a lackadaisical teenager. In conversation, his responses are very limited.",
+  "blurb": "Bob is a lackadaisical teenager. In conversation, his responses are very limited.",
`

	t.Run("unformatted track", func(t *testing.T) {
		want := header + "The below paths are relative to '" + unformattedDir + "'\nNot formatted: config.json\n"
		for _, slug := range unformattedConcept {
			want += notFormatted("concept", slug)
		}
		for _, slug := range unformattedPractice {
			want += notFormatted("practice", slug)
		}
		expect(t, 1, fmtUnformatted, want)
	})

	t.Run("unformatted exercise", func(t *testing.T) {
		expect(t, 1, fmtUnformatted+" -e bob", header+"The below paths are relative to '"+unformattedDir+"'\n"+
			notFormatted("practice", "bob"))
	})

	t.Run("exercise that does not exist", func(t *testing.T) {
		expect(t, 1, fmtUnformatted+" -e foo", header[:strings.Index(header, "\n")+1]+
			"The `-e, --exercise` option was used to specify an exercise slug, but `foo` is not an slug "+
			"in the track config:\n"+filepath.Join(unformattedDir, "config.json")+"\n")
	})

	t.Run("--update, answering no", func(t *testing.T) {
		expectCode(t, 1, fmtUnformatted+" --update -e bob", "n")
		expectNoDiff(t, unformattedDir)
	})

	t.Run("--update --yes, for an unformatted exercise", func(t *testing.T) {
		for range 2 {
			expectCode(t, 0, fmtUnformatted+" --update --yes -e bob", "")
			expectDiffThenRestore(t, unformattedDir, bobDiff, bobPath)
		}
	})

	t.Run("--update --yes, for a formatted exercise", func(t *testing.T) {
		for range 2 {
			expectCode(t, 0, fmtFormatted+" --update --yes -e bob", "")
			expectNoDiff(t, formattedDir)
		}
	})

	t.Run("--update --yes, for every exercise", func(t *testing.T) {
		expectCode(t, 0, fmtFormatted+" --update --yes", "")
		expectDiffThenRestore(t, formattedDir, `--- config.json
+++ config.json
-    "concept": [],
-        "topics": null,
-  "concepts": [],
-  "key_features": [],
+    "execution_mode/compiled",
-    "typing/static",
-    "typing/strong",
-    "execution_mode/compiled",
-    "platform/windows",
-    "platform/mac",
+    "platform/mac",
+    "platform/windows",
+    "typing/static",
+    "typing/strong",
`, "config.json")
	})
}

// viaRoundtrip formats e another way: as all its fields in their canonical
// order, without the optional keys that have empty values.
func viaRoundtrip(e config.ExerciseConfig) string {
	strs := func(list []string) *jsonv.Node {
		n := &jsonv.Node{Kind: jsonv.Array}
		for _, s := range list {
			n.Elems = append(n.Elems, &jsonv.Node{Kind: jsonv.String, Str: s})
		}
		return n
	}
	str := func(s *string) *jsonv.Node {
		if s == nil {
			return &jsonv.Node{}
		}
		return &jsonv.Node{Kind: jsonv.String, Str: *s}
	}
	j, files := jsonv.NewObject(), jsonv.NewObject()
	j.Set("authors", strs(e.Authors))
	if e.Contributors != nil && len(*e.Contributors) > 0 {
		j.Set("contributors", strs(*e.Contributors))
	}
	files.Set("solution", strs(e.Files.Solution))
	files.Set("test", strs(e.Files.Test))
	if e.Kind == "concept" {
		files.Set("exemplar", strs(e.Files.Exemplar))
	} else {
		files.Set("example", strs(e.Files.Example))
	}
	if len(e.Files.Editor) > 0 {
		files.Set("editor", strs(e.Files.Editor))
	}
	if len(e.Files.Invalidator) > 0 {
		files.Set("invalidator", strs(e.Files.Invalidator))
	}
	j.Set("files", files)
	if e.LanguageVersions != "" {
		j.Set("language_versions", str(&e.LanguageVersions))
	}
	if e.Kind == "concept" && e.ForkedFrom != nil && len(*e.ForkedFrom) > 0 {
		j.Set("forked_from", strs(*e.ForkedFrom))
	}
	if e.Kind == "practice" && e.TestRunner != nil && !*e.TestRunner {
		j.Set("test_runner", &jsonv.Node{Kind: jsonv.Bool})
	}
	if e.Representer != nil {
		r := jsonv.NewObject()
		r.Set("version", &jsonv.Node{Kind: jsonv.Int, Int: int64(e.Representer.Version)})
		j.Set("representer", r)
	}
	if e.Icon != "" {
		j.Set("icon", str(&e.Icon))
	}
	j.Set("blurb", str(&e.Blurb))
	for _, kv := range []struct {
		k string
		v *string
	}{{"source", e.Source}, {"source_url", e.SourceURL}} {
		if kv.v != nil && *kv.v != "" {
			j.Set(kv.k, str(kv.v))
		}
	}
	if e.Custom != nil && e.Custom.Kind == jsonv.Object && e.Custom.Len() > 0 {
		j.Set("custom", e.Custom)
	}
	return j.Pretty() + "\n"
}

func TestFmtEveryElixirExerciseConfig(t *testing.T) {
	trackDir := filepath.Join(reposDir, "elixir")
	setupRepo(t, "elixir", trackDir, "8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993") // 2021-10-28
	for _, kind := range []string{"concept", "practice"} {
		for _, dir := range paths.Subdirs(filepath.Join(trackDir, "exercises", kind)) {
			e := config.ReadExerciseConfig(kind, filepath.Join(dir, ".meta", "config.json"))
			if got, want := e.Pretty(config.Fmt), viaRoundtrip(e); got != want {
				t.Errorf("%s:\n%s\nwant:\n%s", dir, got, want)
			}
		}
	}
}

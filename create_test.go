package main

import (
	"os"
	"path/filepath"
	"regexp"
	"testing"

	"github.com/exercism/configlet/internal/jsonv"
)

func TestCreate(t *testing.T) {
	setupProbSpecs(t, "daf620d47ed905409564dec5fa9610664e294bde") // 2021-06-18
	trackDir := filepath.Join(reposDir, "elixir")
	setupRepo(t, "elixir", trackDir, "10a13b6b3b5491511c6e50f3a907d014f263221f") // 2024-01-10
	create := "-t " + trackDir + " create"
	trackConfig := filepath.Join(trackDir, "config.json")
	const updating = "Updating cached 'problem-specifications' data..."

	uuids := regexp.MustCompile(`"uuid": "[^"]+"`)
	expectConfigDiff := func(t *testing.T, want string) {
		t.Helper()
		if got := uuids.ReplaceAllString(diffConcise(t, trackDir), `"uuid": "<UUID>"`); got != want {
			t.Errorf("diff:\n%s\nwant:\n%s", got, want)
		}
	}
	expectFile := func(t *testing.T, path, want string) {
		t.Helper()
		if got, _ := os.ReadFile(path); string(got) != want {
			t.Errorf("%s:\n%s\nwant:\n%s", path, got, want)
		}
	}
	practiceStatus := func(extra ...string) string {
		s := "M  config.json\n" +
			"A  exercises/practice/foo/.docs/instructions.md\n" +
			"A  exercises/practice/foo/.meta/config.json\n" +
			"A  exercises/practice/foo/.meta/example.ex\n" +
			"A  exercises/practice/foo/lib/foo.ex\n"
		for _, e := range extra {
			s += "A  exercises/practice/foo/" + e + "\n"
		}
		return s + "A  exercises/practice/foo/test/foo_test.exs\n"
	}
	conceptStatus := func(slug, file string) string {
		return lines("M  config.json",
			"A  exercises/concept/"+slug+"/.docs/instructions.md",
			"A  exercises/concept/"+slug+"/.docs/introduction.md",
			"A  exercises/concept/"+slug+"/.meta/config.json",
			"A  exercises/concept/"+slug+"/.meta/exemplar.ex",
			"A  exercises/concept/"+slug+"/lib/"+file+".ex",
			"A  exercises/concept/"+slug+"/test/"+file+"_test.exs")
	}

	t.Run("without what to create", func(t *testing.T) {
		expect(t, 1, create, "Please specify `--practice-exercise <slug>`, `--concept-exercise <slug>`, "+
			"`--article <slug>` or `--approach <slug>`\n")
	})

	t.Run("slug of an existing exercise", func(t *testing.T) {
		for _, kind := range []string{"--concept-exercise", "--practice-exercise"} {
			expect(t, 1, create+" "+kind+"=lasagna", "There already is a concept exercise with `lasagna` "+
				"as the slug in the track config:\n"+trackConfig+"\n")
			expect(t, 1, create+" "+kind+"=leap", "There already is a practice exercise with `leap` "+
				"as the slug in the track config:\n"+trackConfig+"\n")
		}
	})

	t.Run("concept exercise with the slug of a problem-specifications exercise", func(t *testing.T) {
		expect(t, 1, create+" --concept-exercise=hangman", lines(updating,
			"There already is an exercise with `hangman` as the slug in the problem specifications repo"))
	})

	t.Run("concept exercise with difficulty", func(t *testing.T) {
		expect(t, 1, create+" --concept-exercise=bar --difficulty 4",
			"The difficulty argument is not supported for concept exercises\n")
	})

	t.Run("concept exercise", func(t *testing.T) {
		expect(t, 0, create+" --concept-exercise=foo-bar", lines(updating, "Created concept exercise 'foo-bar'."))
		expectConfigDiff(t, `--- config.json
+++ config.json
+      },
+      {
+        "slug": "foo-bar",
+        "name": "Foo Bar",
+        "uuid": "<UUID>",
+        "concepts": [],
+        "prerequisites": []
`)
		expectStatusThenReset(t, trackDir, conceptStatus("foo-bar", "foo_bar"))
	})

	t.Run("concept exercise, offline", func(t *testing.T) {
		expect(t, 0, create+" --concept-exercise=foo --offline", "Created concept exercise 'foo'.\n")
		expectStatusThenReset(t, trackDir, conceptStatus("foo", "foo"))
	})

	t.Run("practice exercise not in problem-specifications", func(t *testing.T) {
		expect(t, 0, create+" --practice-exercise=foo", lines(updating, "Created practice exercise 'foo'."))
		expectStatusThenReset(t, trackDir, practiceStatus())
	})

	t.Run("practice exercise not in problem-specifications, offline", func(t *testing.T) {
		expect(t, 0, create+" --practice-exercise=foo --offline", "Created practice exercise 'foo'.\n")
		expectStatusThenReset(t, trackDir, practiceStatus())
	})

	t.Run("practice exercise with difficulty", func(t *testing.T) {
		expect(t, 0, create+" --practice-exercise=foo --difficulty=5", lines(updating, "Created practice exercise 'foo'."))
		expectConfigDiff(t, `--- config.json
+++ config.json
+      },
+      {
+        "slug": "foo",
+        "name": "foo",
+        "uuid": "<UUID>",
+        "practices": [],
+        "prerequisites": [],
+        "difficulty": 5
`)
		expectStatusThenReset(t, trackDir, practiceStatus())
	})

	t.Run("practice exercise with author", func(t *testing.T) {
		expect(t, 0, create+" --practice-exercise=foo --author=bar", lines(updating, "Created practice exercise 'foo'."))
		expectFile(t, filepath.Join(trackDir, "exercises", "practice", "foo", ".meta", "config.json"), `{
  "authors": [
    "bar"
  ],
  "files": {
    "solution": [
      "lib/foo.ex"
    ],
    "test": [
      "test/foo_test.exs"
    ],
    "example": [
      ".meta/example.ex"
    ]
  },
  "blurb": ""
}
`)
		expectStatusThenReset(t, trackDir, practiceStatus())
	})

	t.Run("practice exercise with editor and invalidator files", func(t *testing.T) {
		data, _ := os.ReadFile(trackConfig)
		config, err := jsonv.Parse(string(data), trackConfig)
		if err != nil {
			t.Fatal(err)
		}
		pattern := func(p string) *jsonv.Node {
			return &jsonv.Node{Kind: jsonv.Array, Elems: []*jsonv.Node{{Kind: jsonv.String, Str: p}}}
		}
		config.Get("files").Set("editor", pattern("lib/%{snake_slug}_editor.ex"))
		config.Get("files").Set("invalidator", pattern("lib/%{snake_slug}_invalidator.ex"))
		os.WriteFile(trackConfig, []byte(config.Pretty()+"\n"), 0o644)

		expect(t, 0, create+" --practice-exercise=foo", lines(updating, "Created practice exercise 'foo'."))
		expectFile(t, filepath.Join(trackDir, "exercises", "practice", "foo", ".meta", "config.json"), `{
  "authors": [],
  "files": {
    "solution": [
      "lib/foo.ex"
    ],
    "test": [
      "test/foo_test.exs"
    ],
    "example": [
      ".meta/example.ex"
    ],
    "editor": [
      "lib/foo_editor.ex"
    ],
    "invalidator": [
      "lib/foo_invalidator.ex"
    ]
  },
  "blurb": ""
}
`)
		expectStatusThenReset(t, trackDir, practiceStatus("lib/foo_editor.ex", "lib/foo_invalidator.ex"))
	})
}

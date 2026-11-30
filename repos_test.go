package main

// Tests of configlet's packages that need a track repo or the
// problem-specifications repo.

import (
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/jsonv"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/sync"
)

func TestReadExerciseConfig(t *testing.T) {
	trackDir := filepath.Join(reposDir, "elixir")
	setupRepo(t, "elixir", trackDir, "8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993") // 2021-10-28
	str := func(s string) *string { return &s }
	list := func(s ...string) *[]string { return &s }

	lasagna := config.ReadExerciseConfig("concept",
		filepath.Join(trackDir, "exercises", "concept", "lasagna", ".meta", "config.json"))
	want := config.ExerciseConfig{
		Kind:         "concept",
		KeyOrder:     []string{"blurb", "authors", "contributors", "files", "forked_from", "language_versions"},
		Authors:      []string{"neenjaw"},
		Contributors: list("angelikatyborska"),
		Files: config.ExerciseFiles{
			KeyOrder: []string{"solution", "test", "exemplar"},
			Solution: []string{"lib/lasagna.ex"}, Test: []string{"test/lasagna_test.exs"},
			Exemplar: []string{".meta/exemplar.ex"},
		},
		LanguageVersions: ">=1.10",
		ForkedFrom:       list("csharp/lucians-luscious-lasagna"),
		Blurb:            "Learn about the basics of Elixir by following a lasagna recipe.",
	}
	if !reflect.DeepEqual(lasagna, want) {
		t.Errorf("lasagna: got %+v, want %+v", lasagna, want)
	}

	darts := config.ReadExerciseConfig("practice",
		filepath.Join(trackDir, "exercises", "practice", "darts", ".meta", "config.json"))
	want = config.ExerciseConfig{
		Kind:         "practice",
		KeyOrder:     []string{"authors", "contributors", "files", "blurb", "source"},
		Authors:      []string{"jiegillet"},
		Contributors: list("angelikatyborska"),
		Files: config.ExerciseFiles{
			KeyOrder: []string{"example", "solution", "test"},
			Solution: []string{"lib/darts.ex"}, Test: []string{"test/darts_test.exs"},
			Example: []string{".meta/example.ex"},
		},
		Blurb:  "Write a function that returns the earned points in a single toss of a Darts game.",
		Source: str("Inspired by an exercise created by a professor Della Paolera in Argentina"),
	}
	if !reflect.DeepEqual(darts, want) {
		t.Errorf("darts: got %+v, want %+v", darts, want)
	}

	// When syncing, every Elixir exercise config is written as it is, apart
	// from any `title` key.
	for _, kind := range []string{"concept", "practice"} {
		for _, dir := range paths.Subdirs(filepath.Join(trackDir, "exercises", kind)) {
			path := filepath.Join(dir, ".meta", "config.json")
			data, _ := os.ReadFile(path)
			j, err := jsonv.Parse(string(data), path)
			if err != nil {
				t.Fatal(err)
			}
			if j.Has("title") {
				delete(j.Fields, "title")
				for i, k := range j.Keys {
					if k == "title" {
						j.Keys = append(j.Keys[:i], j.Keys[i+1:]...)
						break
					}
				}
			}
			e := config.ReadExerciseConfig(kind, path)
			if got, want := e.Pretty(config.Sync), j.Pretty()+"\n"; got != want {
				t.Errorf("%s:\n%s\nwant:\n%s", path, got, want)
			}
		}
	}
}

func TestReadMetadata(t *testing.T) {
	setupProbSpecs(t, "7b395a76b22bbd2d2f471dbf60eb3872e6906632") // 2021-10-30
	defer git(t, "-C", psDir, "checkout", "main")
	str := func(s string) *string { return &s }
	for slug, want := range map[string]sync.Metadata{
		"all-your-base": {Blurb: "Convert a number, represented as a sequence of digits in one base, to any other base."},
		"darts": {Blurb: "Write a function that returns the earned points in a single toss of a Darts game.",
			Source: str("Inspired by an exercise created by a professor Della Paolera in Argentina")},
		"two-fer": {Title: "Two-fer", Blurb: `Create a sentence of the form "One for X, one for me.".`,
			SourceURL: str("https://github.com/exercism/problem-specifications/issues/757")},
		"collatz-conjecture": {Blurb: "Calculate the number of steps to reach 1 using the Collatz conjecture.",
			Source:    str("An unsolved problem in mathematics named after mathematician Lothar Collatz"),
			SourceURL: str("https://en.wikipedia.org/wiki/3x_%2B_1_problem")},
		"etl": {Title: "ETL", Blurb: "We are going to do the `Transform` step of an Extract-Transform-Load.",
			Source: str("The Jumpstart Lab team"), SourceURL: str("http://jumpstartlab.com")},
	} {
		got := sync.ReadMetadata(filepath.Join(psDir, "exercises", slug, "metadata.toml"))
		if !reflect.DeepEqual(got, want) {
			t.Errorf("%s: got %+v, want %+v", slug, got, want)
		}
	}
}

func TestFindPracticeExercises(t *testing.T) {
	trackDir := filepath.Join(reposDir, "nim")
	setupRepo(t, "nim", trackDir, "736245965db724cafc5ec8e9dcae83c850b7c5a8") // 2021-10-22
	exercises := sync.FindPracticeExercises(trackDir, "")
	if len(exercises) != 67 {
		t.Fatalf("got %d exercises, want 67", len(exercises))
	}
	set := func(uuids ...string) map[string]bool {
		m := map[string]bool{}
		for _, u := range uuids {
			m[u] = true
		}
		return m
	}
	for i, want := range map[int]sync.PracticeExercise{
		19: {Slug: "hello-world", Included: set("af9ffe10-dc13-42d8-a742-e7bdafac449d"), Excluded: set()},
		64: {Slug: "two-fer", Included: set("1cf3e15a-a3d7-4a87-aeb3-ba1b43bc8dce",
			"3549048d-1a6e-4653-9a79-b0bda163e8d5", "b4c6dbb8-b4fb-42c2-bafd-10785abe7709"), Excluded: set()},
	} {
		if !reflect.DeepEqual(exercises[i], want) {
			t.Errorf("exercise %d: got %+v, want %+v", i, exercises[i], want)
		}
	}
}

func TestCanonicalTests(t *testing.T) {
	// Run once without a cached repo, and once with it.
	os.RemoveAll(psDir)
	for range 2 {
		dir := probspecs.Dir(false)
		exercises := map[string][]probspecs.TestCase{}
		for _, d := range paths.Subdirs(filepath.Join(dir, "exercises")) {
			exercises[filepath.Base(d)] = probspecs.CanonicalTests(dir, filepath.Base(d))
		}
		if len(exercises) < 116 {
			t.Errorf("got %d exercises, want at least 116", len(exercises))
		}
		// Test cases are never removed.
		if n := len(exercises["accumulate"]); n < 5 {
			t.Errorf("accumulate has %d test cases, want at least 5", n)
		}
		if n := len(exercises["acronym"]); n < 9 {
			t.Errorf("acronym has %d test cases, want at least 9", n)
		}
		for slug, want := range map[string]string{
			"accumulate": `{"uuid":"64d97c14-36dd-44a8-9621-2cecebd6ed23","description":"accumulate empty",` +
				`"property":"accumulate","input":{"list":[],"accumulator":"(x) => x * x"},"expected":[]}`,
			"acronym": `{"uuid":"1e22cceb-c5e4-4562-9afe-aef07ad1eaf4","description":"basic",` +
				`"property":"abbreviate","input":{"phrase":"Portable Network Graphics"},"expected":"PNG"}`,
		} {
			if got := exercises[slug][0].String(); got != want {
				t.Errorf("first %s test case: got %s, want %s", slug, got, want)
			}
		}
	}
}

package config

import (
	"math/rand"
	"testing"

	"github.com/exercism/configlet/internal/jsonv"
)

func TestPrettyTrackConfigWithProblemSpecificationsSlug(t *testing.T) {
	// The `problem_specifications_slug` key comes after `name` and before
	// `uuid`, and only for an exercise that has it.
	const contents = `{
  "language": "Scott",
  "slug": "scott",
  "active": true,
  "status": {
    "concept_exercises": false,
    "test_runner": true,
    "representer": false,
    "analyzer": false
  },
  "blurb": "Scott is an unreal programming language.",
  "version": 3,
  "online_editor": {
    "indent_style": "space",
    "indent_size": 2
  },
  "exercises": {
    "practice": [
      {
        "slug": "binary-chop",
        "name": "Binary Search",
        "problem_specifications_slug": "binary-search",
        "uuid": "11111111-1111-4111-8111-111111111111",
        "practices": [],
        "prerequisites": [],
        "difficulty": 3
      },
      {
        "slug": "leap",
        "name": "Leap",
        "uuid": "22222222-2222-4222-8222-222222222222",
        "practices": [],
        "prerequisites": [],
        "difficulty": 1
      }
    ]
  }
}
`
	tc := ParseTrackConfig(contents)
	if got := tc.Pretty(); got != contents {
		t.Errorf("got:\n%s\nwant:\n%s", got, contents)
	}
}

const emptyConcept = `{
  "authors": [],
  "files": {
    "solution": [],
    "test": [],
    "exemplar": []
  },
  "blurb": ""
}
`

const emptyPractice = `{
  "authors": [],
  "files": {
    "solution": [],
    "test": [],
    "example": []
  },
  "blurb": ""
}
`

func expectPretty(t *testing.T, e ExerciseConfig, want string) {
	t.Helper()
	if got := e.Pretty(Fmt); got != want {
		t.Errorf("got:\n%s\nwant:\n%s", got, want)
	}
}

func TestPrettyEmptyExerciseConfig(t *testing.T) {
	expectPretty(t, ExerciseConfig{Kind: "concept"}, emptyConcept)
	expectPretty(t, ExerciseConfig{Kind: "practice"}, emptyPractice)
	// The mandatory keys are put in order.
	keys := []string{"blurb", "authors", "files"}
	expectPretty(t, ExerciseConfig{Kind: "concept", KeyOrder: keys}, emptyConcept)
	expectPretty(t, ExerciseConfig{Kind: "practice", KeyOrder: keys}, emptyPractice)
}

func TestPrettyOmitsEmptyOptionalKeys(t *testing.T) {
	empty := []string{}
	for kind, want := range map[string]string{"concept": emptyConcept, "practice": emptyPractice} {
		expectPretty(t, ExerciseConfig{
			Kind: kind,
			KeyOrder: []string{"contributors", "files", "language_versions", "forked_from", "representer",
				"icon", "source", "source_url", "custom"},
			Contributors: &empty,
			Files:        ExerciseFiles{KeyOrder: []string{"editor"}},
			Custom:       jsonv.NewObject(),
		}, want)
	}
}

func TestPrettyOmitsTrueTestRunner(t *testing.T) {
	yes := true
	expectPretty(t, ExerciseConfig{Kind: "practice", KeyOrder: []string{"test_runner"}, TestRunner: &yes}, emptyPractice)
}

const customJSON = `{
  "foo": true,
  "bar": 7,
  "baz": "hi",
  "stuff": [1, 2, 3],
  "my_object": {
    "foo": false,
    "bar": ["a", "b", "c"]
  }
}`

const prettyCustom = `  "custom": {
    "foo": true,
    "bar": 7,
    "baz": "hi",
    "stuff": [
      1,
      2,
      3
    ],
    "my_object": {
      "foo": false,
      "bar": [
        "a",
        "b",
        "c"
      ]
    }
  }
}
`

func TestPrettyWithRandomKeyOrder(t *testing.T) {
	custom, err := jsonv.Parse(customJSON, "input")
	if err != nil {
		t.Fatal(err)
	}
	str := func(s string) *string { return &s }
	list := func(s ...string) *[]string { return &s }
	no := false
	representer := &Representer{Version: 42}

	concept := ExerciseConfig{
		Kind: "concept",
		KeyOrder: []string{"authors", "contributors", "files", "language_versions", "forked_from", "icon",
			"representer", "blurb", "source", "source_url", "custom"},
		Authors:      []string{"author1"},
		Contributors: list("contributor1"),
		Files: ExerciseFiles{
			KeyOrder: []string{"solution", "test", "exemplar", "editor"},
			Solution: []string{"lasagna.foo"}, Test: []string{"test_lasagna.foo"},
			Exemplar: []string{".meta/exemplar.foo"}, Editor: []string{"extra_file.foo"},
		},
		LanguageVersions: ">=1.2.3",
		ForkedFrom:       list("bar/lovely-lasagna"),
		Representer:      representer,
		Icon:             "myicon",
		Blurb:            "Learn about the basics of Foo by following a lasagna recipe.",
		Source:           str("mysource"),
		SourceURL:        str("https://example.com"),
		Custom:           custom,
	}
	conceptWant := `{
  "authors": [
    "author1"
  ],
  "contributors": [
    "contributor1"
  ],
  "files": {
    "solution": [
      "lasagna.foo"
    ],
    "test": [
      "test_lasagna.foo"
    ],
    "exemplar": [
      ".meta/exemplar.foo"
    ],
    "editor": [
      "extra_file.foo"
    ]
  },
  "language_versions": ">=1.2.3",
  "forked_from": [
    "bar/lovely-lasagna"
  ],
  "representer": {
    "version": 42
  },
  "icon": "myicon",
  "blurb": "Learn about the basics of Foo by following a lasagna recipe.",
  "source": "mysource",
  "source_url": "https://example.com",
` + prettyCustom

	practice := ExerciseConfig{
		Kind: "practice",
		KeyOrder: []string{"authors", "contributors", "files", "language_versions", "test_runner", "icon",
			"representer", "blurb", "source", "source_url", "custom"},
		Authors:      []string{"author1"},
		Contributors: list("contributor1"),
		Files: ExerciseFiles{
			KeyOrder: []string{"solution", "test", "example", "editor"},
			Solution: []string{"darts.foo"}, Test: []string{"test_darts.foo"},
			Example: []string{".meta/example.foo"}, Editor: []string{"extra_file.foo"},
		},
		LanguageVersions: ">=1.2.3",
		TestRunner:       &no,
		Icon:             "myicon",
		Representer:      representer,
		Blurb:            "Write a function that returns the earned points in a single toss of a Darts game.",
		Source:           str("Inspired by an exercise created by a professor Della Paolera in Argentina"),
		SourceURL:        str("https://example.com"),
		Custom:           custom,
	}
	practiceWant := `{
  "authors": [
    "author1"
  ],
  "contributors": [
    "contributor1"
  ],
  "files": {
    "solution": [
      "darts.foo"
    ],
    "test": [
      "test_darts.foo"
    ],
    "example": [
      ".meta/example.foo"
    ],
    "editor": [
      "extra_file.foo"
    ]
  },
  "language_versions": ">=1.2.3",
  "test_runner": false,
  "representer": {
    "version": 42
  },
  "icon": "myicon",
  "blurb": "Write a function that returns the earned points in a single toss of a Darts game.",
  "source": "Inspired by an exercise created by a professor Della Paolera in Argentina",
  "source_url": "https://example.com",
` + prettyCustom

	for _, c := range []struct {
		e    ExerciseConfig
		want string
	}{{concept, conceptWant}, {practice, practiceWant}} {
		for range 100 {
			rand.Shuffle(len(c.e.KeyOrder), func(i, j int) {
				c.e.KeyOrder[i], c.e.KeyOrder[j] = c.e.KeyOrder[j], c.e.KeyOrder[i]
			})
			k := c.e.Files.KeyOrder
			rand.Shuffle(len(k), func(i, j int) { k[i], k[j] = k[j], k[i] })
			expectPretty(t, c.e, c.want)
		}
	}
}

func expectSyncPretty(t *testing.T, e ExerciseConfig, want string) {
	t.Helper()
	if got := e.Pretty(Sync); got != want {
		t.Errorf("got:\n%s\nwant:\n%s", got, want)
	}
}

func TestPrettySync(t *testing.T) {
	expectSyncPretty(t, ExerciseConfig{Kind: "concept"}, emptyConcept)
	expectSyncPretty(t, ExerciseConfig{Kind: "practice"}, emptyPractice)

	expectSyncPretty(t, ExerciseConfig{Kind: "practice", KeyOrder: []string{"authors", "custom"},
		Authors: []string{"foo", "bar"}, Custom: jsonv.NewObject()}, `{
  "authors": [
    "foo",
    "bar"
  ],
  "files": {
    "solution": [],
    "test": [],
    "example": []
  },
  "blurb": "",
  "custom": {}
}
`)

	// A `test_runner` of true is kept when syncing.
	yes := true
	expectSyncPretty(t, ExerciseConfig{Kind: "practice", KeyOrder: []string{"test_runner"}, TestRunner: &yes}, `{
  "authors": [],
  "files": {
    "solution": [],
    "test": [],
    "example": []
  },
  "test_runner": true,
  "blurb": ""
}
`)

	// An optional key can have the value null.
	expectSyncPretty(t, ExerciseConfig{Kind: "practice", KeyOrder: []string{"contributors"}}, `{
  "authors": [],
  "contributors": null,
  "files": {
    "solution": [],
    "test": [],
    "example": []
  },
  "blurb": ""
}
`)
}

func TestPrettySyncPopulated(t *testing.T) {
	custom, _ := jsonv.Parse(customJSON, "input")
	str := func(s string) *string { return &s }
	list := func(s ...string) *[]string { return &s }
	no := false
	keys := func(kindKey string) []string {
		return []string{"authors", "contributors", "files", "language_versions", kindKey, "icon",
			"representer", "blurb", "source", "source_url", "custom"}
	}
	expectSyncPretty(t, ExerciseConfig{
		Kind: "concept", KeyOrder: keys("forked_from"),
		Authors: []string{"author1"}, Contributors: list("contributor1"),
		Files: ExerciseFiles{KeyOrder: []string{"solution", "test", "exemplar", "editor"},
			Solution: []string{"lasagna.foo"}, Test: []string{"test_lasagna.foo"},
			Exemplar: []string{".meta/exemplar.foo"}, Editor: []string{"extra_file.foo"}},
		LanguageVersions: ">=1.2.3", ForkedFrom: list("bar/lovely-lasagna"), Icon: "myicon",
		Representer: &Representer{Version: 42},
		Blurb:       "Learn about the basics of Foo by following a lasagna recipe.",
		Source:      str("mysource"), SourceURL: str("https://example.com"), Custom: custom,
	}, `{
  "authors": [
    "author1"
  ],
  "contributors": [
    "contributor1"
  ],
  "files": {
    "solution": [
      "lasagna.foo"
    ],
    "test": [
      "test_lasagna.foo"
    ],
    "exemplar": [
      ".meta/exemplar.foo"
    ],
    "editor": [
      "extra_file.foo"
    ]
  },
  "language_versions": ">=1.2.3",
  "forked_from": [
    "bar/lovely-lasagna"
  ],
  "icon": "myicon",
  "representer": {
    "version": 42
  },
  "blurb": "Learn about the basics of Foo by following a lasagna recipe.",
  "source": "mysource",
  "source_url": "https://example.com",
`+prettyCustom)

	expectSyncPretty(t, ExerciseConfig{
		Kind: "practice", KeyOrder: keys("test_runner"),
		Authors: []string{"author1"}, Contributors: list("contributor1"),
		Files: ExerciseFiles{KeyOrder: []string{"solution", "test", "example", "editor"},
			Solution: []string{"darts.foo"}, Test: []string{"test_darts.foo"},
			Example: []string{".meta/example.foo"}, Editor: []string{"extra_file.foo"}},
		LanguageVersions: ">=1.2.3", TestRunner: &no, Icon: "myicon",
		Representer: &Representer{Version: 42},
		Blurb:       "Write a function that returns the earned points in a single toss of a Darts game.",
		Source:      str("Inspired by an exercise created by a professor Della Paolera in Argentina"),
		SourceURL:   str("https://example.com"), Custom: custom,
	}, `{
  "authors": [
    "author1"
  ],
  "contributors": [
    "contributor1"
  ],
  "files": {
    "solution": [
      "darts.foo"
    ],
    "test": [
      "test_darts.foo"
    ],
    "example": [
      ".meta/example.foo"
    ],
    "editor": [
      "extra_file.foo"
    ]
  },
  "language_versions": ">=1.2.3",
  "test_runner": false,
  "icon": "myicon",
  "representer": {
    "version": 42
  },
  "blurb": "Write a function that returns the earned points in a single toss of a Darts game.",
  "source": "Inspired by an exercise created by a professor Della Paolera in Argentina",
  "source_url": "https://example.com",
`+prettyCustom)
}

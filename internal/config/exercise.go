package config

import (
	"slices"

	"github.com/exercism/configlet/internal/jsonv"
)

// The keys of an exercise .meta/config.json file, in their canonical order.
var exerciseKeys = []string{"authors", "contributors", "files", "language_versions",
	"forked_from", "test_runner", "representer", "icon", "blurb", "source",
	"source_url", "custom"}

var filesKeys = []string{"solution", "test", "exemplar", "example", "editor", "invalidator"}

// ExerciseFiles is the `files` object of an exercise .meta/config.json file.
// A Concept Exercise has an `exemplar`, and a Practice Exercise an `example`.
type ExerciseFiles struct {
	KeyOrder    []string
	Solution    []string `json:"solution"`
	Test        []string `json:"test"`
	Exemplar    []string `json:"exemplar,concept"`
	Example     []string `json:"example,practice"`
	Editor      []string `json:"editor"`
	Invalidator []string `json:"invalidator"`
}

func (f *ExerciseFiles) RecordKey(key string) {
	if slices.Contains(filesKeys, key) {
		f.KeyOrder = append(f.KeyOrder, key)
	}
}

type Representer struct {
	Version int `json:"version"`
}

// ExerciseConfig is an exercise .meta/config.json file. Kind is "concept" or
// "practice".
type ExerciseConfig struct {
	Kind             string
	KeyOrder         []string
	Authors          []string      `json:"authors"`
	Contributors     *[]string     `json:"contributors"`
	Files            ExerciseFiles `json:"files"`
	LanguageVersions string        `json:"language_versions"`
	ForkedFrom       *[]string     `json:"forked_from,concept"`
	TestRunner       *bool         `json:"test_runner,practice"`
	Representer      *Representer  `json:"representer"`
	Icon             string        `json:"icon"`
	Blurb            string        `json:"blurb"`
	Source           *string       `json:"source"`
	SourceURL        *string       `json:"source_url"`
	Custom           *jsonv.Node   `json:"custom"`
}

func (e *ExerciseConfig) RecordKey(key string) {
	if slices.Contains(exerciseKeys, key) {
		e.KeyOrder = append(e.KeyOrder, key)
	}
}

// ReadExerciseConfig parses the .meta/config.json file at path.
func ReadExerciseConfig(kind, path string) ExerciseConfig {
	e := ExerciseConfig{Kind: kind}
	ReadFile(path, &e, kind)
	return e
}

type Approach struct {
	UUID         string   `json:"uuid"`
	Slug         string   `json:"slug"`
	Title        string   `json:"title"`
	Blurb        string   `json:"blurb"`
	Authors      []string `json:"authors"`
	Contributors []string `json:"contributors"`
	Tags         *Tags    `json:"tags"`
}

// ApproachesConfig is an exercise .approaches/config.json file.
type ApproachesConfig struct {
	Introduction struct {
		Authors      []string `json:"authors"`
		Contributors []string `json:"contributors"`
	} `json:"introduction"`
	Approaches []Approach `json:"approaches"`
}

type Article struct {
	UUID         string   `json:"uuid"`
	Slug         string   `json:"slug"`
	Title        string   `json:"title"`
	Blurb        string   `json:"blurb"`
	Authors      []string `json:"authors"`
	Contributors []string `json:"contributors"`
}

// ArticlesConfig is an exercise .articles/config.json file.
type ArticlesConfig struct {
	Articles []Article `json:"articles"`
}

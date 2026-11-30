package config

import "encoding/json"

// ExerciseFiles is the `files` object of an exercise .meta/config.json file.
// A Concept Exercise has an `exemplar`, and a Practice Exercise an `example`.
type ExerciseFiles struct {
	Solution    []string `json:"solution"`
	Test        []string `json:"test"`
	Exemplar    []string `json:"exemplar,omitempty"`
	Example     []string `json:"example,omitempty"`
	Editor      []string `json:"editor,omitempty"`
	Invalidator []string `json:"invalidator,omitempty"`
}

type Representer struct {
	Version int `json:"version"`
}

// ExerciseConfig is an exercise .meta/config.json file. Kind is "concept" or
// "practice".
type ExerciseConfig struct {
	Kind             string          `json:"-"`
	Authors          []string        `json:"authors"`
	Contributors     *[]string       `json:"contributors,omitempty"`
	Files            ExerciseFiles   `json:"files"`
	LanguageVersions string          `json:"language_versions,omitempty"`
	ForkedFrom       *[]string       `json:"forked_from,omitempty"`
	TestRunner       *bool           `json:"test_runner,omitempty"`
	Representer      *Representer    `json:"representer,omitempty"`
	Icon             string          `json:"icon,omitempty"`
	Blurb            string          `json:"blurb"`
	Source           *string         `json:"source,omitempty"`
	SourceURL        *string         `json:"source_url,omitempty"`
	Custom           json.RawMessage `json:"custom,omitempty"`
}

// ReadExerciseConfig parses the .meta/config.json file at path.
func ReadExerciseConfig(kind, path string) ExerciseConfig {
	e := ExerciseConfig{Kind: kind}
	ReadFile(path, &e)
	return e
}

type Approach struct {
	UUID         string   `json:"uuid"`
	Slug         string   `json:"slug"`
	Title        string   `json:"title"`
	Blurb        string   `json:"blurb"`
	Authors      []string `json:"authors"`
	Contributors []string `json:"contributors,omitempty"`
	Tags         *Tags    `json:"tags,omitempty"`
}

// ApproachesConfig is an exercise .approaches/config.json file.
type ApproachesConfig struct {
	Introduction *struct {
		Authors      []string `json:"authors"`
		Contributors []string `json:"contributors,omitempty"`
	} `json:"introduction,omitempty"`
	Approaches []Approach `json:"approaches,omitempty"`
}

type Article struct {
	UUID         string   `json:"uuid"`
	Slug         string   `json:"slug"`
	Title        string   `json:"title"`
	Blurb        string   `json:"blurb"`
	Authors      []string `json:"authors"`
	Contributors []string `json:"contributors,omitempty"`
}

// ArticlesConfig is an exercise .articles/config.json file.
type ArticlesConfig struct {
	Articles []Article `json:"articles,omitempty"`
}

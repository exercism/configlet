// Package config reads and writes a track's JSON configuration files.
package config

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"

	"github.com/exercism/configlet/internal/jsonfile"
	"github.com/exercism/configlet/internal/ui"
)

// Status is the `status` of an exercise. A missing status implies "active".
type Status int

const (
	StatusMissing Status = iota
	StatusWip
	StatusBeta
	StatusActive
	StatusDeprecated
)

var statusNames = []string{"missing", "wip", "beta", "active", "deprecated"}

func (s Status) String() string { return statusNames[s] }

func (s *Status) UnmarshalText(b []byte) error { return parseEnum(b, statusNames, (*int)(s)) }

// Visible reports whether the website shows exercises with this status.
func (s Status) Visible() bool {
	return s == StatusMissing || s == StatusBeta || s == StatusActive
}

// parseEnum sets *v to the index of b in names, ignoring the case of all but
// the first character, and ignoring underscores.
func parseEnum(b []byte, names []string, v *int) error {
	norm := func(s string) string {
		if s == "" {
			return s
		}
		return s[:1] + strings.ReplaceAll(strings.ToLower(s[1:]), "_", "")
	}
	for i, n := range names {
		if norm(n) == norm(string(b)) {
			*v = i
			return nil
		}
	}
	return errors.New("invalid enum value")
}

type IndentStyle int

var indentStyleNames = []string{"space", "tab"}

func (s IndentStyle) String() string { return indentStyleNames[s] }

func (s *IndentStyle) UnmarshalText(b []byte) error {
	return parseEnum(b, indentStyleNames, (*int)(s))
}

func (s Status) MarshalText() ([]byte, error)      { return []byte(s.String()), nil }
func (s IndentStyle) MarshalText() ([]byte, error) { return []byte(s.String()), nil }

// StringSet is a list of strings that drops repeated values when decoded.
type StringSet []string

func (s *StringSet) UnmarshalJSON(b []byte) error {
	var list []string
	if err := json.Unmarshal(b, &list); err != nil {
		return err
	}
	*s = StringSet{}
	for _, v := range list {
		if !slices.Contains(*s, v) {
			*s = append(*s, v)
		}
	}
	return nil
}

// The order of the fields in these structs is the order that fmt writes.

type ConceptExercise struct {
	Slug          string    `json:"slug"`
	Name          string    `json:"name"`
	UUID          string    `json:"uuid"`
	Concepts      StringSet `json:"concepts"`
	Prerequisites StringSet `json:"prerequisites"`
	Status        Status    `json:"status,omitempty"`
}

type PracticeExercise struct {
	Slug                      string    `json:"slug"`
	Name                      string    `json:"name"`
	ProblemSpecificationsSlug *string   `json:"problem_specifications_slug,omitempty"`
	UUID                      string    `json:"uuid"`
	Practices                 StringSet `json:"practices"`
	Prerequisites             StringSet `json:"prerequisites"`
	Difficulty                int       `json:"difficulty"`
	Status                    Status    `json:"status,omitempty"`
	Topics                    StringSet `json:"topics,omitempty"`
}

// SpecSlug returns the slug of the exercise in problem-specifications.
func (e PracticeExercise) SpecSlug() string {
	if e.ProblemSpecificationsSlug != nil {
		return *e.ProblemSpecificationsSlug
	}
	return e.Slug
}

type Exercises struct {
	Concept  []ConceptExercise  `json:"concept,omitempty"`
	Practice []PracticeExercise `json:"practice,omitempty"`
	Foregone StringSet          `json:"foregone,omitempty"`
}

type FilePatterns struct {
	Solution    []string `json:"solution,omitempty"`
	Test        []string `json:"test,omitempty"`
	Example     []string `json:"example,omitempty"`
	Exemplar    []string `json:"exemplar,omitempty"`
	Editor      []string `json:"editor,omitempty"`
	Invalidator []string `json:"invalidator,omitempty"`
}

type Tags struct {
	All []string `json:"all,omitempty"`
	Any []string `json:"any,omitempty"`
	Not []string `json:"not,omitempty"`
}

type Concept struct {
	UUID string `json:"uuid"`
	Slug string `json:"slug"`
	Name string `json:"name"`
	Tags *Tags  `json:"tags,omitempty"`
}

type KeyFeature struct {
	Title   string `json:"title"`
	Content string `json:"content"`
	Icon    string `json:"icon"`
}

type TrackConfig struct {
	Language string `json:"language,omitempty"`
	Slug     string `json:"slug,omitempty"`
	Active   bool   `json:"active"`
	Status   struct {
		ConceptExercises bool `json:"concept_exercises"`
		TestRunner       bool `json:"test_runner"`
		Representer      bool `json:"representer"`
		Analyzer         bool `json:"analyzer"`
	} `json:"status"`
	Blurb        string `json:"blurb,omitempty"`
	Version      int    `json:"version"`
	OnlineEditor struct {
		IndentStyle         IndentStyle `json:"indent_style"`
		IndentSize          int         `json:"indent_size"`
		HighlightjsLanguage string      `json:"highlightjs_language,omitempty"`
	} `json:"online_editor"`
	TestRunner *struct {
		AverageRunTime int `json:"average_run_time"`
	} `json:"test_runner,omitempty"`
	Files       FilePatterns `json:"files"`
	Exercises   Exercises    `json:"exercises"`
	Concepts    []Concept    `json:"concepts,omitempty"`
	KeyFeatures []KeyFeature `json:"key_features,omitempty"`
	Tags        StringSet    `json:"tags,omitempty"`
}

// checkSlugs exits if an exercise slug is not kebab-case.
func (t *TrackConfig) checkSlugs() {
	var slugs []string
	for _, e := range t.Exercises.Concept {
		slugs = append(slugs, e.Slug)
	}
	for _, e := range t.Exercises.Practice {
		slugs = append(slugs, e.Slug)
	}
	for _, slug := range slugs {
		if !IsKebabCase(slug) {
			ui.Fatal("Error: the track `config.json` file contains an exercise slug of " +
				fmt.Sprintf("%q, which is not a kebab-case string", slug))
		}
	}
}

// ReadFile parses the JSON file at path into v, and returns the file's
// contents. If the file can't be read or parsed, it writes an error and exits.
func ReadFile(path string, v any) []byte {
	data, err := os.ReadFile(path)
	if err != nil {
		ui.Fatal("Error: cannot open: " + path)
	}
	if len(data) == 0 {
		return data
	}
	if err := jsonfile.Unmarshal(data, v); err != nil {
		ui.Fatal(fmt.Sprintf("JSON parsing error:\n%s: %s", path, err))
	}
	return data
}

// ReadTrackConfig parses the track config.json file at path.
func ReadTrackConfig(path string) TrackConfig {
	var t TrackConfig
	ReadFile(path, &t)
	t.checkSlugs()
	return t
}

// ParseTrackConfig parses data, which is the contents of a track
// config.json file that has already passed some checks. If it can't be
// parsed, that is a bug in configlet.
func ParseTrackConfig(data string) TrackConfig {
	var t TrackConfig
	if err := jsonfile.Unmarshal([]byte(data), &t); err != nil {
		ui.Error(fmt.Sprintf("JSON parsing error:\nconfig.json: %s\n\n%s", err, bugNotice))
	}
	t.checkSlugs()
	return t
}

const bugNotice = `--------------------------------------------------------------------------------
THIS IS A CONFIGLET BUG. PLEASE REPORT IT.

The JSON parsing error above should not occur - it indicates a bug in configlet!

If you are seeing this, please open an issue in this repo:
https://github.com/exercism/configlet

Please include:
- a copy of the error message above
- the contents of the track ` + "`config.json`" + ` file at the time ` + "`configlet lint`" + ` ran

Thank you.
--------------------------------------------------------------------------------
`

// IsKebabCase reports whether s matches ^[a-z0-9]+(-[a-z0-9]+)*$.
func IsKebabCase(s string) bool {
	if s == "" || s[0] == '-' || s[len(s)-1] == '-' || strings.Contains(s, "--") {
		return false
	}
	for i := 0; i < len(s); i++ {
		if c := s[i]; !(c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '-') {
			return false
		}
	}
	return true
}

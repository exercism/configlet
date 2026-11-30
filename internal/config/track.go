// Package config reads and writes a track's JSON configuration files.
package config

import (
	"errors"
	"fmt"
	"os"
	"strings"

	"github.com/exercism/configlet/internal/jsonv"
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

type ConceptExercise struct {
	Slug          string          `json:"slug"`
	Name          string          `json:"name"`
	UUID          string          `json:"uuid"`
	Concepts      jsonv.StringSet `json:"concepts"`
	Prerequisites jsonv.StringSet `json:"prerequisites"`
	Status        Status          `json:"status"`
}

type PracticeExercise struct {
	Slug                      string           `json:"slug"`
	Name                      string           `json:"name"`
	ProblemSpecificationsSlug *string          `json:"problem_specifications_slug,camel"`
	UUID                      string           `json:"uuid"`
	Practices                 jsonv.StringSet  `json:"practices"`
	Prerequisites             jsonv.StringSet  `json:"prerequisites"`
	Difficulty                int              `json:"difficulty"`
	Topics                    *jsonv.StringSet `json:"topics"`
	Status                    Status           `json:"status"`
}

// SpecSlug returns the slug of the exercise in problem-specifications.
func (e PracticeExercise) SpecSlug() string {
	if e.ProblemSpecificationsSlug != nil {
		return *e.ProblemSpecificationsSlug
	}
	return e.Slug
}

func checkSlug(slug string) {
	if !IsKebabCase(slug) {
		ui.Fatal("Error: the track `config.json` file contains an exercise slug of " +
			fmt.Sprintf("%q, which is not a kebab-case string", slug))
	}
}

func (e *ConceptExercise) AfterDecode()  { checkSlug(e.Slug) }
func (e *PracticeExercise) AfterDecode() { checkSlug(e.Slug) }

type Exercises struct {
	Concept  []ConceptExercise  `json:"concept"`
	Practice []PracticeExercise `json:"practice"`
	Foregone jsonv.StringSet    `json:"foregone"`
}

type FilePatterns struct {
	Solution    []string `json:"solution"`
	Test        []string `json:"test"`
	Exemplar    []string `json:"exemplar"`
	Example     []string `json:"example"`
	Editor      []string `json:"editor"`
	Invalidator []string `json:"invalidator"`
}

type Tags struct {
	All []string `json:"all"`
	Any []string `json:"any"`
	Not []string `json:"not"`
}

func (t *Tags) empty() bool { return t == nil || len(t.All)+len(t.Any)+len(t.Not) == 0 }

type Concept struct {
	Name string `json:"name"`
	Slug string `json:"slug"`
	UUID string `json:"uuid"`
	Tags *Tags  `json:"tags"`
}

type KeyFeature struct {
	Icon    string `json:"icon"`
	Title   string `json:"title"`
	Content string `json:"content"`
}

type TrackConfig struct {
	Language   string       `json:"language"`
	Slug       string       `json:"slug"`
	Active     bool         `json:"active"`
	Blurb      string       `json:"blurb"`
	Version    int          `json:"version"`
	Exercises  Exercises    `json:"exercises"`
	Files      FilePatterns `json:"files"`
	Concepts   []Concept    `json:"concepts"`
	TestRunner struct {
		AverageRunTime int `json:"average_run_time,camel"`
	} `json:"test_runner,camel"`
	OnlineEditor struct {
		IndentStyle         IndentStyle `json:"indent_style,camel"`
		IndentSize          int         `json:"indent_size,camel"`
		HighlightjsLanguage string      `json:"highlightjs_language,camel"`
	} `json:"online_editor,camel"`
	KeyFeatures []KeyFeature `json:"key_features,camel"`
	Status      struct {
		ConceptExercises bool `json:"concept_exercises,camel"`
		TestRunner       bool `json:"test_runner,camel"`
		Representer      bool `json:"representer"`
		Analyzer         bool `json:"analyzer"`
	} `json:"status"`
	Tags jsonv.StringSet `json:"tags"`
}

// ReadFile parses the JSON file at path into v. If the file can't be read or
// parsed, it writes an error and exits.
func ReadFile(path string, v any, kind string) {
	data, err := os.ReadFile(path)
	if err != nil {
		ui.Fatal("Error: cannot open: " + path)
	}
	if len(data) == 0 {
		return
	}
	if err := jsonv.Decode(string(data), v, kind); err != nil {
		var de *jsonv.DecodeError
		if !errors.As(err, &de) {
			ui.Error(err.Error())
		}
		ui.Fatal(fmt.Sprintf("JSON parsing error:\n%s%s", path, decodeErrorDetails(de, string(data))))
	}
}

// ReadTrackConfig parses the track config.json file at path.
func ReadTrackConfig(path string) TrackConfig {
	var t TrackConfig
	ReadFile(path, &t, "")
	return t
}

// ParseTrackConfig parses data, which is the contents of a track
// config.json file that has already passed some checks. If it can't be
// parsed, that is a bug in configlet.
func ParseTrackConfig(data string) TrackConfig {
	var t TrackConfig
	if err := jsonv.Decode(data, &t, ""); err != nil {
		var de *jsonv.DecodeError
		if !errors.As(err, &de) {
			ui.Error(err.Error())
		}
		ui.Error(fmt.Sprintf("JSON parsing error:\nconfig.json%s\n\n%s",
			decodeErrorDetails(de, data), bugNotice))
	}
	return t
}

// decodeErrorDetails returns "(line, col): message" for err.
func decodeErrorDetails(err *jsonv.DecodeError, data string) string {
	line, col := 1, 1
	for i := 0; i < len(data) && i != err.Offset; i++ {
		if data[i] == '\n' {
			line++
			col = 0
		}
		col++
	}
	return fmt.Sprintf("(%d, %d): %s", line, col, err.Msg)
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

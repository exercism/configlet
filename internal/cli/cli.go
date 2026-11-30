// Package cli reads configlet's command line.
package cli

import (
	"fmt"
	"math"
	"os"
	"runtime"
	"slices"
	"strings"

	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

type Command string

const (
	Completion Command = "completion"
	Config     Command = "config"
	Create     Command = "create"
	Fmt        Command = "fmt"
	Generate   Command = "generate"
	Info       Command = "info"
	Lint       Command = "lint"
	Sync       Command = "sync"
	Uuid       Command = "uuid"
)

// The kinds of data that `configlet sync` can check, in the order it checks them.
const (
	Docs      = "docs"
	Filepaths = "filepaths"
	Metadata  = "metadata"
	Tests     = "tests"
)

var AllScopes = []string{Docs, Filepaths, Metadata, Tests}

// Conf holds the command and options given on the command line.
type Conf struct {
	Command   Command
	TrackDir  string
	Verbosity ui.Verbosity

	Shell        string // For `completion`. "nil" means that no shell was chosen.
	ProbSpecsDir bool   // For `config`.

	// For `create`.
	Approach         string
	Article          string
	PracticeExercise string
	ConceptExercise  string
	Author           string
	Difficulty       int // 0 means that no difficulty was given.

	Exercise string
	Offline  bool
	Update   bool
	Yes      bool

	Scope     []string // For `sync`, in the order of AllScopes.
	TestsMode string   // For `sync`: "choose", "include" or "exclude".

	Num int // For `uuid`.
}

func (c *Conf) InScope(kind string) bool { return slices.Contains(c.Scope, kind) }

// FullScope reports whether sync operates on every kind of data.
func (c *Conf) FullScope() bool { return len(c.Scope) == len(AllScopes) }

func (c *Conf) addScope(kind string) {
	if !c.InScope(kind) {
		c.Scope = append(c.Scope, kind)
		slices.SortFunc(c.Scope, func(a, b string) int {
			return slices.Index(AllScopes, a) - slices.Index(AllScopes, b)
		})
	}
}

// option describes a command-line option. The order of options matters: a
// single-letter option matches the first option with that short letter.
type option struct {
	name     string // The long name, in camelCase.
	short    byte   // 0 if the option has no short form.
	noValue  bool
	commands []Command // Empty for a global option.
}

var options = []option{
	{name: "help", short: 'h', noValue: true},
	{name: "version", noValue: true},
	{name: "trackDir", short: 't'},
	{name: "verbosity", short: 'v'},
	{name: "approach", commands: []Command{Create}},
	{name: "article", commands: []Command{Create}},
	{name: "conceptExercise", commands: []Command{Create}},
	{name: "practiceExercise", commands: []Command{Create}},
	{name: "author", short: 'a', commands: []Command{Create}},
	{name: "difficulty", short: 'd', commands: []Command{Create}},
	{name: "shell", short: 's', commands: []Command{Completion}},
	{name: "problemSpecificationsDirectory", noValue: true, commands: []Command{Config}},
	{name: "exercise", short: 'e', commands: []Command{Create, Fmt, Generate, Sync}},
	{name: "update", short: 'u', noValue: true, commands: []Command{Fmt, Generate, Sync}},
	{name: "yes", short: 'y', noValue: true, commands: []Command{Fmt, Generate, Sync}},
	{name: "offline", short: 'o', noValue: true, commands: []Command{Create, Info, Sync}},
	{name: "docs", noValue: true, commands: []Command{Sync}},
	{name: "filepaths", noValue: true, commands: []Command{Sync}},
	{name: "metadata", noValue: true, commands: []Command{Sync}},
	{name: "tests", commands: []Command{Sync}},
	{name: "num", short: 'n', commands: []Command{Uuid}},
}

var commandNames = []string{"nil", "completion", "config", "create", "fmt", "generate",
	"info", "lint", "sync", "uuid"}

// identNormalize lowercases s and removes underscores after the first
// character, as Nim does when it compares identifiers.
func identNormalize(s string) string {
	if s == "" {
		return s
	}
	return s[:1] + strings.ReplaceAll(strings.ToLower(s[1:]), "_", "")
}

func findOption(key string) *option {
	if len(key) == 1 {
		for i := range options {
			if options[i].short == key[0] {
				return &options[i]
			}
		}
	}
	for i := range options {
		if strings.ToLower(options[i].name) == key {
			return &options[i]
		}
	}
	return nil
}

// Parse reads the command line in args (without the program name). It exits
// with an error message if args are invalid, and exits after showing the
// help or the version when asked.
func Parse(args []string, version string) Conf {
	ui.HelpText = helpText(version)
	cwd := paths.Cwd()
	conf := Conf{TrackDir: cwd, Verbosity: ui.Normal}

	for _, tok := range tokenize(args) {
		if tok.isArg {
			conf.handleArgument(tok.key)
		} else {
			conf.handleOption(tok, version)
		}
	}

	switch conf.Command {
	case "", "nil":
		showHelp()
	case Completion:
		if conf.Shell == "" || conf.Shell == "nil" {
			ui.Error("Please choose a shell. For example: `configlet completion -s bash`")
		}
	case Config:
		if !conf.ProbSpecsDir {
			ui.Error("Please choose an option. The available options for 'config' are:\n" +
				"      --problem-specifications-directory")
		}
	case Sync:
		if len(conf.Scope) == 0 {
			conf.Scope = slices.Clone(AllScopes)
		}
	}
	return conf
}

func showHelp() {
	ui.Echo(ui.HelpText)
	ui.Exit(0)
}

func (conf *Conf) handleArgument(key string) {
	if conf.Command != "" {
		ui.Error(fmt.Sprintf("invalid argument for command '%s': '%s'", conf.Command, key))
	}
	lower := strings.ToLower(key)
	if lower == "help" {
		showHelp()
	}
	if !slices.Contains(commandNames, identNormalize(lower)) {
		msg := fmt.Sprintf("invalid command: '%s'", key)
		if lower == "format" {
			msg += "\nDid you mean 'fmt'?"
		}
		ui.Error(msg)
	}
	*conf = Conf{Command: Command(identNormalize(lower)), TrackDir: conf.TrackDir,
		Verbosity: conf.Verbosity, TestsMode: "choose", Num: 1}
}

func (tok token) describe(withValue bool) string {
	prefix := "--"
	if tok.short {
		prefix = "-"
	}
	if withValue && tok.val != "" {
		return fmt.Sprintf("'%s%s': '%s'", prefix, tok.key, tok.val)
	}
	return fmt.Sprintf("'%s%s'", prefix, tok.key)
}

// enumValue returns the value in allowed that val names, either in full or by
// its first letter.
func enumValue(tok token, allowed ...string) string {
	val := strings.ToLower(tok.val)
	if len(val) == 1 {
		for _, a := range allowed {
			if a[0] == val[0] {
				return a
			}
		}
	}
	if slices.Contains(allowed, identNormalize(val)) {
		return identNormalize(val)
	}
	ui.Error("invalid value for " + tok.describe(true))
	return ""
}

// parseNatural reads the leading digits of s (after an optional '+'),
// saturating at the maximum int. It returns -1 if s doesn't start with a digit.
func parseNatural(s string) int {
	s = strings.TrimPrefix(s, "+")
	if s == "" || !isDigit(s[0]) {
		return -1
	}
	n := 0
	for i := 0; i < len(s) && isDigit(s[i]); i++ {
		d := int(s[i] - '0')
		if n <= (math.MaxInt-d)/10 {
			n = n*10 + d
		} else {
			n = math.MaxInt
		}
		for i+1 < len(s) && s[i+1] == '_' {
			i++
		}
	}
	return n
}

func isDigit(c byte) bool { return c >= '0' && c <= '9' }

func (conf *Conf) handleOption(tok token, version string) {
	key := strings.ToLower(strings.NewReplacer("_", "", "-", "").Replace(tok.key))
	opt := findOption(key)
	if opt == nil {
		if key == "p" || key == "probspecsdir" {
			fmt.Fprint(os.Stderr, probSpecsDirRemoved)
		}
		ui.Error("invalid option: " + tok.describe(false))
	}
	if tok.val == "" && !opt.noValue && opt.name != "tests" {
		ui.Error(tok.describe(false) + " was given without a value")
	}

	switch opt.name {
	case "help":
		showHelp()
	case "version":
		ui.Echo(version)
		ui.Exit(0)
	case "trackDir":
		conf.TrackDir = tok.val
		return
	case "verbosity":
		v := enumValue(tok, "quiet", "normal", "detailed")
		conf.Verbosity = ui.Verbosity(slices.Index([]string{"quiet", "normal", "detailed"}, v))
		return
	}

	if conf.Command == "" {
		ui.Error("invalid global option: " + tok.describe(false))
	}
	if !slices.Contains(opt.commands, conf.Command) {
		ui.Error(fmt.Sprintf("invalid option for '%s': %s", conf.Command, tok.describe(false)))
	}

	switch opt.name {
	case "shell":
		conf.Shell = enumValue(tok, "nil", "bash", "fish", "zsh")
	case "problemSpecificationsDirectory":
		conf.ProbSpecsDir = true
	case "approach":
		conf.Approach = tok.val
	case "article":
		conf.Article = tok.val
	case "conceptExercise":
		conf.ConceptExercise = tok.val
	case "practiceExercise":
		conf.PracticeExercise = tok.val
	case "author":
		conf.Author = tok.val
	case "difficulty":
		n := parseNatural(tok.val)
		if n < 1 || n > 10 {
			ui.Error(fmt.Sprintf("value for %s is not between  1 to 10: %s", tok.describe(false), tok.val))
		}
		conf.Difficulty = n
	case "exercise":
		conf.Exercise = tok.val
	case "update":
		conf.Update = true
	case "yes":
		conf.Yes = true
	case "offline":
		conf.Offline = true
	case "docs", "filepaths", "metadata":
		conf.addScope(opt.name)
	case "tests":
		conf.TestsMode = "choose"
		if tok.val != "" {
			conf.TestsMode = enumValue(tok, "choose", "include", "exclude")
		}
		conf.addScope(Tests)
	case "num":
		n := parseNatural(tok.val)
		if n < 1 {
			ui.Error(fmt.Sprintf("value for %s is not a positive integer: %s", tok.describe(false), tok.val))
		}
		conf.Num = n
	}
}

const probSpecsDirRemoved = `The --prob-specs-dir option was removed in configlet 4.0.0-beta.1 (April 2022).
A plain ` + "`configlet sync`" + ` now caches the cloned problem-specifications in your
user's cache directory - there is no longer an option to configure the location.
Performing an offline sync now requires only one option (--offline), but you
must first run a ` + "`configlet sync`" + ` command without --offline at least once on
your machine.
`

func helpText(version string) string {
	exe := ""
	if runtime.GOOS == "windows" {
		exe = ".exe"
	}
	return fmt.Sprintf(help, version, exe)
}

const help = `configlet %s
The official tool for managing Exercism language track repositories.

Usage:
  configlet%s [global-options] <command> [command-options]

Commands:
  completion  Output a completion script for a given shell
  config      Print configlet's own configuration
  create      Add a new exercise, approach or article
  fmt         Format the exercise 'config.json' files
  generate    Generate Concept Exercise 'introduction.md' files from 'introduction.md.tpl' files
  info        Print some information about the track
  lint        Check the track configuration for correctness
  sync        Check or update Practice Exercise docs, metadata, and tests from 'problem-specifications'.
              Check or populate missing 'files' values for Concept/Practice Exercises from the track 'config.json'.
  uuid        Output new (version 4) UUIDs, suitable for the value of a 'uuid' key

Options for completion:
  -s, --shell <shell>                     Choose the shell type (required)
                                          Allowed values: b[ash], f[ish], z[sh]

Options for config:
      --problem-specifications-directory  Print the path of the cached 'problem-specifications' repo

Options for create:
      --approach <slug>                   The slug of the approach
      --article <slug>                    The slug of the article
      --practice-exercise <slug>          The slug of the practice exercise
      --concept-exercise <slug>           The slug of the concept exercise
  -e, --exercise <slug>                   Only operate on this exercise
  -o, --offline                           Do not update the cached 'problem-specifications' data
  -a, --author                            The author of the exercise, approach or article
  -d, --difficulty                        The difficulty of the exercise (default: 1)

Options for fmt:
  -e, --exercise <slug>                   Only operate on this exercise
  -u, --update                            Prompt to write formatted files
  -y, --yes                               Auto-confirm the prompt from --update

Options for generate:
  -e, --exercise <slug>                   Only operate on this exercise
  -u, --update                            Prompt to write generated files
  -y, --yes                               Auto-confirm the prompt from --update

Options for info:
  -o, --offline                           Do not update the cached 'problem-specifications' data

Options for sync:
  -e, --exercise <slug>                   Only operate on this exercise
  -o, --offline                           Do not update the cached 'problem-specifications' data
  -u, --update                            Prompt to update the unsynced track data
  -y, --yes                               Auto-confirm prompts from --update for updating docs, filepaths, and metadata
      --docs                              Sync Practice Exercise '.docs/introduction.md' and '.docs/instructions.md' files
      --filepaths                         Populate empty 'files' values in Concept/Practice exercise '.meta/config.json' files
      --metadata                          Sync Practice Exercise '.meta/config.json' metadata values
      --tests [mode]                      Sync Practice Exercise '.meta/tests.toml' files.
                                          The mode value specifies how missing tests are handled when using --update.
                                          Allowed values: c[hoose], i[nclude], e[xclude] (default: choose)

Options for uuid:
  -n, --num <int>                         Number of UUIDs to output

Global options:
  -h, --help                              Show this help message and exit
      --version                           Show this tool's version information and exit
  -t, --track-dir <dir>                   Specify a track directory to use instead of the current directory
  -v, --verbosity <verbosity>             The verbosity of output.
                                          Allowed values: q[uiet], n[ormal], d[etailed] (default: normal)`

// Package ui writes configlet's output and reads the user's answers.
//
// Lint problems and warnings on stdout are buffered until configlet exits or
// calls Echo, so when stdout and stderr go to the same place, an error
// message appears before them, as it always has.
package ui

import (
	"bufio"
	"fmt"
	"io"
	"os"
	"strings"

	"golang.org/x/term"
)

type Verbosity int

const (
	Quiet Verbosity = iota
	Normal
	Detailed
)

var (
	Stdout       = bufio.NewWriterSize(os.Stdout, 1<<16)
	ColorStdout  = useColor(os.Stdout)
	ColorStderr  = useColor(os.Stderr)
	Level        = Normal
	PrintedWarn  bool
	stdin        = bufio.NewReader(os.Stdin)
	HelpText     string // Set by the cli package.
	stdinIsInput = term.IsTerminal(int(os.Stdin.Fd()))
)

const (
	red    = "\x1b[31m"
	yellow = "\x1b[33m"
	Blue   = "\x1b[34m"
	Reset  = "\x1b[0m"
)

func useColor(f *os.File) bool {
	if _, ok := os.LookupEnv("CI"); ok {
		return true
	}
	_, noColor := os.LookupEnv("NO_COLOR")
	return term.IsTerminal(int(f.Fd())) && !noColor && os.Getenv("TERM") != "dumb"
}

// StdinIsTerminal reports whether the user can answer prompts.
func StdinIsTerminal() bool { return stdinIsInput }

// Exit writes any buffered output and exits with code.
func Exit(code int) {
	Stdout.Flush()
	os.Exit(code)
}

// Fatal writes msg to stderr and exits with 1.
func Fatal(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	Exit(1)
}

// Echo writes a line to stdout straight away.
func Echo(s string) {
	fmt.Fprintln(Stdout, s)
	Stdout.Flush()
}

// LogNormal writes a line straight away, unless the verbosity is quiet.
func LogNormal(s string) {
	if Level >= Normal {
		Echo(s)
	}
}

// LogDetailed writes a line straight away when the verbosity is detailed.
func LogDetailed(s string) {
	if Level >= Detailed {
		Echo(s)
	}
}

func colored(w io.Writer, color, s string, useColor bool) {
	if useColor {
		fmt.Fprintf(w, "%s%s%s\n", color, s, Reset)
	} else {
		fmt.Fprintln(w, s)
	}
}

// Problem writes a lint-style problem: a description, a path, and an
// optional annotation.
func Problem(description, path, annotation string) {
	prefix := description + ":"
	colored(Stdout, red, prefix, ColorStdout)
	fmt.Fprintln(Stdout, path)
	if annotation != "" {
		if ColorStdout {
			colored(Stdout, yellow, annotation, true)
		} else {
			fmt.Fprintln(Stdout, prefix+annotation)
		}
	}
	fmt.Fprint(Stdout, "\n")
}

// Warn writes a warning, followed by extra (when given) and a blank line.
func Warn(msg, extra string) {
	warn(msg, extra, true)
}

// WarnNoBlankLine is Warn without the final blank line.
func WarnNoBlankLine(msg, extra string) {
	warn(msg, extra, false)
}

func warn(msg, extra string, blankLine bool) {
	if ColorStdout {
		colored(Stdout, yellow, msg, true)
	} else {
		fmt.Fprintln(Stdout, "Warning: "+msg)
	}
	if extra != "" {
		fmt.Fprintln(Stdout, extra)
	}
	if blankLine {
		fmt.Fprint(Stdout, "\n")
	}
	PrintedWarn = true
}

// ErrorWithoutHelp writes an error to stderr and exits with 1.
func ErrorWithoutHelp(msg string) {
	writeError(msg)
	Exit(1)
}

// Error writes an error and the help message to stderr, and exits with 1.
func Error(msg string) {
	writeError(msg)
	firstLine, _, _ := strings.Cut(HelpText, "\n")
	fmt.Fprintf(os.Stderr, "\n%s\n\n%s\n", strings.Repeat("-", len(firstLine)), HelpText)
	Exit(1)
}

func writeError(msg string) {
	if ColorStderr {
		fmt.Fprint(os.Stderr, red+"Error: "+Reset)
	} else {
		fmt.Fprint(os.Stderr, "Error: ")
	}
	fmt.Fprintln(os.Stderr, msg)
}

// ErrorLine writes a red description and a path to stderr.
func ErrorLine(description, path string) {
	colored(os.Stderr, red, description+":", ColorStderr)
	fmt.Fprintf(os.Stderr, "%s\n\n", path)
}

// ReadLine reads a line from stdin. If stdin has ended, it exits with an
// error.
func ReadLine() string {
	line, err := stdin.ReadString('\n')
	if err != nil && line == "" {
		Error("EOF reached")
	}
	line = strings.TrimSuffix(line, "\n")
	return strings.TrimSuffix(line, "\r")
}

// Confirm writes question to stderr until the user answers yes or no.
func Confirm(question string) bool {
	for {
		fmt.Fprintf(os.Stderr, "%s ([y]es/[n]o)? ", question)
		switch strings.ToLower(ReadLine()) {
		case "y", "yes":
			return true
		case "n", "no":
			return false
		}
		fmt.Fprintln(os.Stderr, "Unrecognized response. Please answer [y]es or [n]o.")
	}
}

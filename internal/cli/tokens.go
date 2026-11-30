package cli

import (
	"slices"
	"strings"
)

// token is one command-line argument or option, with its value.
type token struct {
	isArg bool
	short bool
	key   string
	val   string
}

// The options that never take a value. A long option takes the next argument
// as its value when that argument doesn't start with '-'.
var (
	shortNoValue = "huyo"
	longNoValue  = []string{"help", "version", "update", "yes", "offline", "docs",
		"filepaths", "metadata", "problemspecificationsdirectory"}
)

// tokenize splits args into arguments and options. An option's value can
// follow it after a space, '=' or ':', or directly for a short option
// (as in -n5).
func tokenize(args []string) []token {
	var toks []token
	for i := 0; i < len(args); i++ {
		arg := args[i]
		switch {
		case arg == "--":
			for _, a := range args[i+1:] {
				toks = append(toks, token{isArg: true, key: a})
			}
			return toks
		case strings.HasPrefix(arg, "--"):
			if sep := strings.IndexAny(arg, "=:"); sep > 2 {
				toks = append(toks, token{key: arg[2:sep], val: arg[sep+1:]})
				continue
			}
			tok := token{key: arg[2:]}
			if !takesNoValue(tok.key) && i+1 < len(args) && !strings.HasPrefix(args[i+1], "-") {
				i++
				tok.val = args[i]
			}
			toks = append(toks, tok)
		case strings.HasPrefix(arg, "-") && len(arg) > 1:
			for j := 1; j < len(arg); j++ {
				tok := token{short: true, key: arg[j : j+1]}
				rest := arg[j+1:]
				switch {
				case rest != "" && strings.ContainsAny(rest[:1], "=:"):
					tok.val = rest[1:]
				case strings.Contains(shortNoValue, tok.key):
					toks = append(toks, tok)
					continue
				case rest != "":
					tok.val = rest
				case i+1 < len(args):
					i++
					tok.val = args[i]
				}
				toks = append(toks, tok)
				break
			}
		default:
			toks = append(toks, token{isArg: true, key: arg})
		}
	}
	return toks
}

// takesNoValue reports whether the long option key never takes a value. A
// key matches an option when it is a prefix of exactly one option's name.
func takesNoValue(key string) bool {
	n := normalize(key)
	var matches []string
	for _, name := range longNoValue {
		if strings.HasPrefix(name, n) {
			matches = append(matches, name)
		}
	}
	return len(matches) == 1 || slices.Contains(matches, n)
}

// normalize keeps the first character of s, and lowercases the rest without
// '_' or '-'.
func normalize(s string) string {
	if s == "" {
		return s
	}
	return s[:1] + strings.ToLower(strings.NewReplacer("_", "", "-", "").Replace(s[1:]))
}

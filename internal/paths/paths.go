// Package paths joins and lists file paths the way configlet always has, so
// that paths in its output stay the same.
package paths

import (
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
)

const sep = string(filepath.Separator)

func isSep(c byte) bool { return c == '/' || c == filepath.Separator }

// Join joins parts with the separator. Unlike filepath.Join, it keeps a
// leading "." (so "." and "config.json" give "./config.json"), and it keeps a
// trailing separator on the last part.
func Join(parts ...string) string {
	result := ""
	state := 0 // Bit 0: the path is absolute. Other bits: the number of components.
	for _, p := range parts {
		trailing := strings.HasSuffix(p, "/") || strings.HasSuffix(p, sep) ||
			p == "" && result != "" && isSep(result[len(result)-1])
		result = trimEnd(result)
		result, state = addNormalized(result, state, p)
		if trailing && result != "" && !isSep(result[len(result)-1]) {
			result += sep
		}
	}
	return result
}

// trimEnd removes trailing separators and "/." from s, keeping a root "/".
func trimEnd(s string) string {
	if s == "" {
		return s
	}
	i := stripEnd(s)
	if i == 0 {
		return sep
	}
	return s[:i]
}

func stripEnd(s string) int {
	i := len(s)
	for i >= 1 {
		if isSep(s[i-1]) || s[i-1] == '.' && i >= 2 && isSep(s[i-2]) {
			i--
		} else {
			break
		}
	}
	return i
}

func addNormalized(result string, state int, x string) (string, int) {
	i := 0
	notFirst := state>>1 > 0
	if notFirst {
		for i < len(x) && isSep(x[i]) {
			i++
		}
	}
	for i < len(x) {
		start := i
		if !notFirst && isSep(x[i]) {
			i++
		} else {
			for i < len(x) && !isSep(x[i]) {
				i++
			}
		}
		comp := x[start:i]
		for i < len(x) && isSep(x[i]) {
			i++
		}
		notFirst = true
		addSep := func() {
			if result != "" && !isSep(result[len(result)-1]) {
				result += sep
			}
		}
		switch {
		case state>>1 == 0 && len(comp) == 1 && isSep(comp[0]):
			if result == "" || !isSep(result[len(result)-1]) {
				result += sep
			}
			state |= 1
		case comp == "..":
			if state>>1 >= 1 {
				d := len(result)
				for d-1 > state&1 && !isSep(result[d-1]) {
					d--
				}
				if d > 0 {
					result = result[:d-1]
					state -= 2
				}
			} else {
				addSep()
				result += comp
			}
		case comp == ".":
		case comp != "":
			addSep()
			result += comp
			state += 2
		}
	}
	if result == "" && x != "" {
		result = "."
	}
	return result, state
}

// CacheDir returns configlet's cache directory, honouring XDG_CACHE_HOME.
func CacheDir() string {
	var dir string
	switch runtime.GOOS {
	case "windows":
		dir = os.Getenv("LOCALAPPDATA")
	case "darwin":
		dir = os.Getenv("XDG_CACHE_HOME")
		if dir == "" {
			dir = Join(os.Getenv("HOME"), "Library/Caches")
		}
	default:
		dir = os.Getenv("XDG_CACHE_HOME")
		if dir == "" {
			dir = Join(os.Getenv("HOME"), ".cache")
		}
	}
	return Join(trimEnd(dir), "exercism", "configlet")
}

// Subdirs returns the paths of the directories in dir, in alphabetical order.
// It returns nothing if dir doesn't exist.
func Subdirs(dir string) []string {
	entries, _ := os.ReadDir(dir)
	var result []string
	for _, e := range entries {
		if e.Type().IsDir() {
			result = append(result, Join(dir, e.Name()))
		}
	}
	slices.Sort(result)
	return result
}

func FileExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && !info.IsDir()
}

func DirExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.IsDir()
}

// Rel returns path relative to base.
func Rel(path, base string) string {
	if rel, err := filepath.Rel(base, path); err == nil {
		return rel
	}
	return path
}

// withTrailingSep returns dir ending in exactly one separator.
func withTrailingSep(dir string) string {
	return dir[:stripEnd(dir)] + sep
}

// Cwd returns the current directory with symlinks resolved, as getcwd does.
func Cwd() string {
	dir, _ := os.Getwd()
	if resolved, err := filepath.EvalSymlinks(dir); err == nil {
		return resolved
	}
	return dir
}

// Child returns the path of parts in dir. Unlike Join, it keeps each part as
// it is, even when empty, as in "exercises/concept//.meta".
func Child(dir string, parts ...string) string {
	return withTrailingSep(dir) + strings.Join(parts, sep)
}

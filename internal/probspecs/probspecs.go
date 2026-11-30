// Package probspecs manages configlet's cached clone of the
// exercism/problem-specifications repo, and reads its canonical data.
package probspecs

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"

	"github.com/exercism/configlet/internal/jsonfile"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

// CacheDir returns the location of the cached problem-specifications repo.
func CacheDir() string {
	return paths.Join(paths.CacheDir(), "problem-specifications")
}

// run runs git with args in dir, and returns its combined output and exit
// code. Every line of the output ends in a newline.
func run(dir string, args ...string) (string, int) {
	cmd := exec.Command("git", args...)
	cmd.Dir = dir
	out, err := cmd.CombinedOutput()
	s := strings.ReplaceAll(string(out), "\r\n", "\n")
	if s != "" && !strings.HasSuffix(s, "\n") {
		s += "\n"
	}
	if err != nil {
		if exitErr, ok := err.(*exec.ExitError); ok {
			return s, exitErr.ExitCode()
		}
		ui.Error(err.Error())
	}
	return s, 0
}

// errGit is returned by mustGit when git fails, after it has written the
// output to stderr.
type errGit struct{}

func (errGit) Error() string { return "" }

// mustGit runs git in dir. If git fails, it writes the output and msg to
// stderr and returns errGit.
func mustGit(dir, msg string, args ...string) (string, error) {
	out, code := run(dir, args...)
	if code != 0 {
		fmt.Fprintln(os.Stderr, out)
		if msg == "" {
			msg = "Error when running `git " + strings.Join(args, " ") + "`"
		}
		fmt.Fprintln(os.Stderr, msg)
		return out, errGit{}
	}
	return out, nil
}

// check runs git like mustGit, and exits with an error if git fails.
func check(dir, msg string, args ...string) string {
	out, err := mustGit(dir, msg, args...)
	if err != nil {
		ui.Error("")
	}
	return out
}

// clone clones the Exercism repo named repo to dest, and exits if that fails.
func clone(repo, dest string) {
	url := "https://github.com/exercism/" + repo
	args := []string{"clone", "--single-branch", "--", url, dest}
	fmt.Fprintf(os.Stderr, "Cloning %s... ", url)
	out, code := run("", args...)
	if code != 0 {
		fmt.Fprintf(os.Stderr, "failure\n%s\n", out)
		ui.Exit(1)
	}
	fmt.Fprintln(os.Stderr, "success")
}

// Dir returns the cached problem-specifications directory. Unless offline is
// true, it first clones the repo, or updates it to the latest upstream main.
func Dir(offline bool) string {
	dir := CacheDir()
	if paths.DirExists(dir) {
		validate(dir, offline)
	} else if offline {
		ui.Fatal(fmt.Sprintf(`Error: --offline was passed, but there is no cached 'problem-specifications' repo at:
  '%s'
Please run once without --offline to clone 'problem-specifications' to that location.

If you currently have no (or limited) network connectivity, but you do have a local
'problem-specifications' elsewhere, you can copy it to the above location and then
use it with --offline.`, dir))
	} else {
		if err := os.MkdirAll(filepath.Dir(dir), 0o755); err != nil {
			ui.Fatal("Error: " + err.Error())
		}
		clone("problem-specifications", dir)
	}
	return dir
}

// validate exits with an error unless dir is a clean problem-specifications
// repo on main. When online, it also updates main from upstream.
func validate(dir string, offline bool) {
	ui.LogDetailed("Using cached 'problem-specifications' dir: " + dir)

	root := check(dir, "the directory at the cached problem-specifications location is "+
		"not a git repository: '"+dir+"'", "rev-list", "--max-parents=0", "HEAD")
	if root != "8ba81069dab8e96a53630f3e51446487b6ec9212\n" {
		ui.Error("the git repo at the cached problem-specifications location has an " +
			"unexpected initial commit: '" + dir + "'")
	}
	check(dir, "the cached problem-specifications working directory is not clean: '"+dir+"'",
		"diff-index", "--quiet", "HEAD")

	if offline {
		// Keep the checked-out commit, which lets a user sync from an older
		// commit on main.
		check(dir, "the checked-out commit is not on the 'main'branch: '"+dir+"'",
			"merge-base", "--is-ancestor", "HEAD", "main")
		return
	}
	check(dir, "failed to checkout 'main' in the cached problem-specifications directory: '"+dir+"'",
		"checkout", "main")
	remote := remoteName(dir)

	if !fetched {
		fetch(dir, remote)
		fetched = true
	}
	check(dir, "failed to merge 'main' in problem-specifications directory: '"+dir+"'",
		"merge", "--ff-only", remote+"/main")
}

// fetched records whether this run has fetched from upstream.
var fetched bool

func fetch(dir, remote string) {
	ui.LogNormal("Updating cached 'problem-specifications' data...")
	if _, err := mustGit(dir, "failed to fetch 'main' in problem-specifications directory: '"+dir+"'",
		"fetch", "--quiet", remote, "main"); err != nil {
		format := "commit %H%nAuthor:     %an <%ae>%nCommitDate: %cD%n%n    %s"
		commit := strings.TrimSpace(check(dir, "", "log", "-n1", "--format="+format))
		commit = "    " + strings.ReplaceAll(commit, "\n", "\n    ")
		ui.ErrorWithoutHelp(`Unable to update the problem-specifications cache.

You can either:

- ensure that you have network connectivity, and run the same configlet command again
- or add the '--offline' option to skip updating the cache

The most recent commit in the problem-specifications cache is:

` + commit)
	}
}

// remoteName returns the name of the git remote that points to
// exercism/problem-specifications on GitHub.
func remoteName(dir string) string {
	remotes := check(dir, "could not run `git remote -v` in the cached "+
		"problem-specifications directory: '"+dir+"'", "remote", "-v")
	for _, line := range strings.Split(remotes, "\n") {
		line = strings.TrimLeft(line, " \t")
		end := 0
		for end < len(line) && isIdentChar(line[end]) {
			end++
		}
		name, rest := line[:end], strings.TrimLeft(line[end:], " \t")
		url, ok := strings.CutSuffix(rest, "fetch)")
		if ok && url != "" && strings.Contains(url, "github.com") &&
			strings.Contains(url, "exercism/problem-specifications") {
			return name
		}
	}
	ui.Error("there is no remote that points to 'exercism/problem-specifications' at " +
		"'github.com' in the cached problem-specifications directory: '" + dir + "'")
	return ""
}

func isIdentChar(c byte) bool {
	return c == '_' || c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9'
}

// TestCase is a test case in canonical-data.json. Its description is prefixed
// with the descriptions of the groups that contain it, as in
// "Top 3 scores -> Latest score".
type TestCase struct {
	UUID         string `json:"uuid"`
	Description  string `json:"description"`
	Reimplements string `json:"reimplements"`
	// JSON holds the test case as it appears in canonical-data.json.
	JSON json.RawMessage `json:"-"`
}

// Pretty returns the test case as indented JSON.
func (t TestCase) Pretty() string {
	var b bytes.Buffer
	json.Indent(&b, t.JSON, "", "  ")
	return b.String()
}

// CanonicalTests returns every test case for the exercise slug, or nothing
// if the exercise has no canonical data.
func CanonicalTests(dir, slug string) []TestCase {
	path := paths.Join(dir, "exercises", slug, "canonical-data.json")
	if !paths.FileExists(path) {
		return nil
	}
	data, err := os.ReadFile(path)
	if err != nil {
		ui.Error(err.Error())
	}
	cases, err := flatten(data, "")
	if err != nil {
		ui.Error(path + ": " + err.Error())
	}
	return cases
}

func flatten(data json.RawMessage, prefix string) ([]TestCase, error) {
	var c struct {
		TestCase
		Cases []json.RawMessage `json:"cases"`
	}
	if err := jsonfile.Unmarshal(data, &c); err != nil {
		return nil, err
	}
	if c.UUID != "" {
		c.Description = prefix + c.Description
		c.JSON = data
		return []TestCase{c.TestCase}, nil
	}
	if c.Description != "" {
		prefix += c.Description + " -> "
	}
	var cases []TestCase
	for _, data := range c.Cases {
		group, err := flatten(data, prefix)
		if err != nil {
			return nil, err
		}
		cases = append(cases, group...)
	}
	return cases, nil
}

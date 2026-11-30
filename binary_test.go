package main

// These tests build the configlet binary and run it, mostly against clones of
// real track repos at known commits. Clones live in testdata/repos, and the
// cached problem-specifications repo lives in testdata/repos/cache, so the
// tests never touch the user's own cache.

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"testing"
)

var (
	binary   string
	reposDir string
	psDir    string // The cached problem-specifications repo.
)

func TestMain(m *testing.M) {
	tmp, err := os.MkdirTemp("", "configlet-test")
	if err != nil {
		panic(err)
	}
	binary = filepath.Join(tmp, "configlet")
	if runtime.GOOS == "windows" {
		binary += ".exe"
	}
	// To test another build, such as an earlier release, set CONFIGLET_BINARY.
	if b := os.Getenv("CONFIGLET_BINARY"); b != "" {
		binary = b
	} else if out, err := exec.Command("go", "build", "-o", binary, ".").CombinedOutput(); err != nil {
		panic(string(out))
	}
	reposDir, _ = filepath.Abs(filepath.Join("testdata", "repos"))
	cache := filepath.Join(reposDir, "cache")
	os.Setenv("XDG_CACHE_HOME", cache)
	os.Setenv("LOCALAPPDATA", cache)
	os.Unsetenv("CI")
	os.Setenv("NO_COLOR", "1")
	psDir = filepath.Join(cache, "exercism", "configlet", "problem-specifications")
	code := m.Run()
	os.RemoveAll(tmp)
	os.Exit(code)
}

// run runs configlet with the space-separated args, giving input on stdin,
// and returns its combined stdout and stderr, and its exit code.
func run(input, args string) (string, int) {
	cmd := exec.Command(binary, strings.Fields(args)...)
	cmd.Stdin = strings.NewReader(input)
	out, err := cmd.CombinedOutput()
	if exitErr, ok := err.(*exec.ExitError); ok {
		return string(out), exitErr.ExitCode()
	} else if err != nil {
		panic(err)
	}
	return string(out), 0
}

// expect checks that running configlet with args exits with code and prints
// want.
func expect(t *testing.T, code int, args, want string) {
	t.Helper()
	out, got := run("", args)
	if got != code {
		t.Errorf("configlet %s: exit code %d, want %d\noutput:\n%s", args, got, code, out)
	}
	if out != want {
		t.Errorf("configlet %s: output:\n%s\nwant:\n%s", args, out, want)
	}
}

// expectContains checks that running configlet with args exits with code and
// prints text containing want.
func expectContains(t *testing.T, code int, args, want string) {
	t.Helper()
	out, got := run("", args)
	if got != code || !strings.Contains(out, want) {
		t.Errorf("configlet %s: exit code %d (want %d), output:\n%s\nwant it to contain:\n%s", args, got, code, out, want)
	}
}

// expectCode checks that running configlet with args, given input, exits with
// code.
func expectCode(t *testing.T, code int, args, input string) {
	t.Helper()
	if out, got := run(input, args); got != code {
		t.Errorf("configlet %s: exit code %d, want %d\noutput:\n%s", args, got, code, out)
	}
}

// unindent removes the leading spaces from each line of s.
func unindent(s string) string {
	return regexp.MustCompile(`(?m)^ +`).ReplaceAllString(s, "")
}

// lines joins its arguments, ending each with a newline.
func lines(ls ...string) string { return strings.Join(ls, "\n") + "\n" }

func git(t *testing.T, args ...string) string {
	t.Helper()
	out, err := exec.Command("git", args...).CombinedOutput()
	if err != nil {
		t.Fatalf("git %s: %v\n%s", strings.Join(args, " "), err, out)
	}
	return string(out)
}

// setupRepo clones the Exercism repo named name into dest if needed, and
// checks out commit.
func setupRepo(t *testing.T, name, dest, commit string) {
	t.Helper()
	if _, err := os.Stat(dest); err != nil {
		os.MkdirAll(filepath.Dir(dest), 0o755)
		git(t, "clone", "--single-branch", "--", "https://github.com/exercism/"+name, dest)
	}
	git(t, "-C", dest, "checkout", "--force", commit)
	// These old commits have a float `average_run_time`, which is now an int.
	fix := map[string][2]string{"nim": {"3.0", "3"}, "elixir": {"4.1", "4"}}
	if f, ok := fix[name]; ok {
		path := filepath.Join(dest, "config.json")
		data, _ := os.ReadFile(path)
		data = []byte(strings.ReplaceAll(string(data), `"average_run_time": `+f[0], `"average_run_time": `+f[1]))
		os.WriteFile(path, data, 0o644)
		git(t, "-C", dest, "commit", "--allow-empty", "-a", "-m", "config: convert `average_run_time` to int")
	}
}

// setupProbSpecs checks out commit in the cached problem-specifications repo.
func setupProbSpecs(t *testing.T, commit string) {
	setupRepo(t, "problem-specifications", psDir, commit)
}

// diffConcise returns the lines of `git diff` in dir that start with + or -.
func diffConcise(t *testing.T, dir string) string {
	t.Helper()
	diff := git(t, "--no-pager", "-C", dir, "diff", "--no-ext-diff", "--text", "--unified=0",
		"--no-prefix", "--color=never")
	var b strings.Builder
	for _, line := range strings.Split(diff, "\n") {
		if strings.HasPrefix(line, "+") || strings.HasPrefix(line, "-") {
			b.WriteString(line + "\n")
		}
	}
	return b.String()
}

// expectDiffThenRestore checks the diff in dir, then restores restorePath.
func expectDiffThenRestore(t *testing.T, dir, want, restorePath string) {
	t.Helper()
	if got := diffConcise(t, dir); got != want {
		t.Errorf("diff:\n%s\nwant:\n%s", got, want)
	}
	git(t, "-C", dir, "restore", restorePath)
}

// expectStatusThenReset checks the short `git status` in dir after staging
// everything, then resets dir.
func expectStatusThenReset(t *testing.T, dir, want string) {
	t.Helper()
	git(t, "-C", dir, "add", ".")
	if got := git(t, "--no-pager", "-C", dir, "status", "--short"); got != want {
		t.Errorf("status:\n%s\nwant:\n%s", got, want)
	}
	git(t, "-C", dir, "reset", "--hard")
}

func expectNoDiff(t *testing.T, dir string) {
	t.Helper()
	if err := exec.Command("git", "-C", dir, "diff", "--exit-code").Run(); err != nil {
		t.Errorf("unexpected diff in %s", dir)
	}
}

func TestInvalidArguments(t *testing.T) {
	bad := []string{"h", "halp", "-", "_", "__", "foo", "FOO", "f-o-o", "f_o_o", "f--o"}
	for _, arg := range bad {
		expectContains(t, 1, arg, fmt.Sprintf("invalid command: '%s'", arg))
		expectContains(t, 1, "sync "+arg, fmt.Sprintf("invalid argument for command 'sync': '%s'", arg))
	}
	for _, opt := range []string{"--halp", "--updatee"} {
		expectContains(t, 1, opt, fmt.Sprintf("invalid option: '%s'", opt))
		expectContains(t, 1, "sync "+opt, fmt.Sprintf("invalid option: '%s'", opt))
	}
	for _, ov := range [][2]string{{"--verbosity", "foo"}, {"--verbosity", "f"}, {"-v", "foo"},
		{"-v", "f"}, {"-v", "--update"}, {"-v", "-u"}, {"-v", "-t=foo"}, {"-v", "--verbosity"}} {
		for _, sep := range []string{" ", "=", ":"} {
			expectContains(t, 1, "sync "+ov[0]+sep+ov[1], fmt.Sprintf("invalid value for '%s': '%s'", ov[0], ov[1]))
		}
	}
	for _, c := range [][2]string{{"uuid", "-u"}, {"uuid", "--tests choose"}, {"sync", "-n 10"}} {
		opt := strings.Fields(c[1])[0]
		expectContains(t, 1, c[0]+" "+c[1], fmt.Sprintf("invalid option for '%s': '%s'", c[0], opt))
	}
	expectContains(t, 1, "uuid sync", "invalid argument for command 'uuid': 'sync'")
	expectContains(t, 1, "sync uuid", "invalid argument for command 'sync': 'uuid'")
	for _, args := range []string{"uuid -n5 sync", "uuid -n5 sync -u", "sync -u uuid", "sync -u -o uuid -n5"} {
		expectContains(t, 1, args, "invalid argument for command")
	}
}

func TestReadmeContainsUsage(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("the usage differs by its .exe and line endings")
	}
	out, _ := run("", "--help")
	readme, _ := os.ReadFile("README.md")
	if usage := out[strings.Index(out, "Usage"):]; !strings.Contains(string(readme), usage) {
		t.Errorf("README.md lacks the usage:\n%s", usage)
	}
}

func TestHelp(t *testing.T) {
	usage := "Usage:\n  configlet [global-options] <command> [command-options]"
	if runtime.GOOS == "windows" {
		usage = strings.Replace(usage, "configlet", "configlet.exe", 1)
	}
	for _, args := range []string{"help", "-h", "--help", "-H", "--HELP", "--hElP", "--HeLp",
		"--H--e-L__p", "--help --update", "sync -uh", "-hu", "-ho", "sync -oh"} {
		expectContains(t, 0, args, usage)
	}
}

func TestCompletion(t *testing.T) {
	for _, shell := range []string{"bash", "fish", "zsh"} {
		data, _ := os.ReadFile(filepath.Join("completions", "configlet."+shell))
		want := strings.ReplaceAll(string(data), "\r\n", "\n")
		c := shell[:1]
		for _, args := range []string{"--shell " + shell, "--shell " + c, "-s " + shell, "-s " + c, "-s" + c} {
			expect(t, 0, "completion "+args, want)
		}
	}
	expectContains(t, 1, "completion -s powershell", "invalid value for '-s': 'powershell'")
	expectContains(t, 1, "completion", "Please choose a shell. For example: `configlet completion -s bash`")
}

func TestConfig(t *testing.T) {
	expect(t, 0, "config --problem-specifications-directory", psDir+"\n")
	expectContains(t, 1, "config", "Please choose an option. The available options for 'config' are:")
	expectContains(t, 1, "config", "\n      --problem-specifications-directory")
	expectContains(t, 1, "config --offline", "invalid option for 'config': '--offline'")
}

var uuidPattern = regexp.MustCompile(`^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`)

func TestUuid(t *testing.T) {
	for _, args := range []string{"uuid", "uuid -n 100", "uuid -vq -n " + strings.Repeat("9", 50)} {
		out, code := run("", args)
		if code != 0 {
			t.Errorf("configlet %s: exit code %d", args, code)
		}
		for _, line := range strings.Split(strings.TrimSpace(out), "\n") {
			if !uuidPattern.MatchString(line) {
				t.Errorf("configlet %s: %q is not a version 4 UUID", args, line)
			}
		}
	}
}

func TestVersion(t *testing.T) {
	out, code := run("", "--version")
	if code != 0 || !regexp.MustCompile(`^\d+\.\d+\.\d+`).MatchString(out) {
		t.Errorf("configlet --version: exit code %d, output %q", code, out)
	}
}

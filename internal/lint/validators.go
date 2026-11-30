package lint

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/jsonfile"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

const jsonRoot = "the top-level JSON element"

// q returns s in backticks for a message.
func q(s string) string {
	switch s {
	case "":
		return "the empty string"
	case jsonRoot:
		return s
	}
	return "`" + s + "`"
}

func joinKey(context, key string) string {
	if context == "" {
		return key
	}
	return context + "." + key
}

func format(context, key string) string { return q(joinKey(context, key)) }

// fail prints a problem and returns false, so that a check can end with
// `return fail(...)`.
func fail(msg, path, annotation string) bool {
	ui.Problem(msg, path, annotation)
	return false
}

// rule describes how to check a value. The zero value checks that a value is
// present and is a non-blank string.
type rule struct {
	context    string
	optional   bool
	annotation string

	// For strings.
	allowed      []string // In the order that error messages list them.
	url          bool
	maxChars     int // 0 means no limit.
	kebab        bool
	uuid         bool
	filesPattern bool
	analyzerTag  bool
	inArray      bool

	// For arrays. By default, an array must have at least one item.
	uniqueValues bool
	emptyOK      bool
	exactLen     int // 0 means any length.

	// For integers.
	min, max int
}

func (r rule) lenOK(n int) bool { return r.exactLen == 0 || n == r.exactLen }

func (r rule) lenMsg(context string, n int) string {
	return fmt.Sprintf("The %s array has length %d, but it must have length of exactly %d", q(context), n, r.exactLen)
}

// get returns data[key], or nil if data is not an object or lacks key.
func get(data any, key string) any {
	m, _ := data.(map[string]any)
	return m[key]
}

// hasKey reports whether data is an object with key, even if its value is null.
func hasKey(data any, key string) bool {
	m, _ := data.(map[string]any)
	_, ok := m[key]
	return ok
}

// has reports whether data has key, and if it's missing and required, prints
// a problem.
func has(data any, key, path string, r rule) bool {
	if hasKey(data, key) {
		return true
	}
	if !r.optional {
		fail(fmt.Sprintf("The %s key is missing", format(r.context, key)), path, "")
	}
	return false
}

func isObject(data any, key, path string, r rule) bool {
	if _, ok := data.(map[string]any); ok {
		return true
	}
	return fail(fmt.Sprintf("The value of %s is not an object", format(r.context, key)), path, r.annotation)
}

func hasObject(data any, key, path string, r rule) bool {
	if has(data, key, path, r) {
		return isObject(get(data, key), key, path, rule{annotation: r.annotation})
	}
	return r.optional
}

var seenUUIDs = map[string]bool{}

var filesPlaceholders = []string{"snake_slug", "kebab_slug", "camel_slug", "pascal_slug"}

func isString(data any, key, path string, r rule) bool {
	ctx := format(r.context, key)
	s, isStr := data.(string)
	switch {
	case isStr:
	case data == nil:
		if r.optional {
			return true
		}
		return fail(fmt.Sprintf("The value of %s is `null`, but it must be a string", ctx), path, r.annotation)
	default:
		if r.inArray {
			return fail(fmt.Sprintf("The %s array contains a non-string: %s", ctx, q(jsonfile.Compact(data))), path, r.annotation)
		}
		return fail(fmt.Sprintf("The value of %s is %s, but it must be a string", ctx, q(jsonfile.Compact(data))), path, r.annotation)
	}

	ok := true
	switch {
	case len(r.allowed) > 0:
		if !contains(r.allowed, s) {
			msg := fmt.Sprintf("The value of %s is %s, but it must be one of ", ctx, q(s))
			if r.inArray {
				msg = fmt.Sprintf("The %s array contains %s, which is not one of ", ctx, q(s))
			}
			if len(r.allowed) < 6 {
				msg += `{"` + strings.Join(r.allowed, `", "`) + `"}`
			} else {
				msg += "the allowed values"
			}
			ok = fail(msg, path, r.annotation)
		}
	case r.url:
		if !(strings.HasPrefix(s, "https://") || strings.HasPrefix(s, "http://") || strings.HasPrefix(s, "www")) {
			ok = fail(fmt.Sprintf("The %s value is %s, but it must be a valid URL", q(key), q(s)), path, r.annotation)
		}
	case s == "":
		if r.inArray {
			return fail(fmt.Sprintf("The %s array contains a zero-length string", ctx), path, r.annotation)
		}
		return fail(fmt.Sprintf("The value of %s is a zero-length string", ctx), path, r.annotation)
	case isBlank(s):
		if r.inArray {
			return fail(fmt.Sprintf("The %s array contains a whitespace-only string", ctx), path, r.annotation)
		}
		return fail(fmt.Sprintf("The value of %s is a whitespace-only string", ctx), path, r.annotation)
	default:
		switch {
		case r.kebab:
			if !config.IsKebabCase(s) {
				msg := fmt.Sprintf("The %s value is %s, but it must be a lowercase and kebab-case string", ctx, q(s))
				if r.inArray {
					msg = fmt.Sprintf("The %s array contains %s, but every value must be lowercase and kebab-case", ctx, q(s))
				}
				ok = fail(msg, path, r.annotation)
			}
		case r.uuid:
			if seenUUIDs[s] {
				ok = fail(fmt.Sprintf("A %s value is %s, which is not unique on the track", ctx, q(s)), path, r.annotation)
			}
			seenUUIDs[s] = true
			if !IsUUIDv4(s) {
				ok = fail(fmt.Sprintf("A %s value is %s, which is not a lowercased version 4 UUID", ctx, q(s)), path, r.annotation)
			}
		case r.filesPattern:
			if IsFilesPattern(s) {
				if strings.Contains(s, "%{") && !strings.Contains(s, "}") {
					ui.Warn(fmt.Sprintf("A %s value is %s, which contains a possible malformed placeholder. "+
						"It contains `%%{` but not the terminating `}` character", ctx, q(s))+":", path)
				}
			} else {
				ok = fail(fmt.Sprintf("A %s value is %s, which is not a valid file pattern. Allowed placeholders "+
					"are: %%{snake_slug}, %%{kebab_slug}, %%{camel_slug}, and %%{pascal_slug}", ctx, q(s)), path, r.annotation)
			}
		case r.analyzerTag:
			ok = validAnalyzerTag(s, key, path, r)
		}
		if r.maxChars > 0 && len(s) > r.maxChars {
			if n := utf8.RuneCountInString(s); n > r.maxChars {
				trunc := s
				if n > 25 {
					trunc = string([]rune(s)[:25])
				}
				ok = fail(fmt.Sprintf("The value of %s that starts with %s... is %d characters, "+
					"but it must not exceed %d characters", ctx, q(trunc), n, r.maxChars), path, r.annotation)
			}
		}
	}
	return ok
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

func isBlank(s string) bool { return strings.TrimFunc(s, isASCIISpace) == "" }

func isASCIISpace(r rune) bool { return r < 128 && unicode.IsSpace(r) }

func validAnalyzerTag(s, key, path string, r rule) bool {
	category, value, found := strings.Cut(s, ":")
	if !found || category == "" || value == "" {
		return fail(fmt.Sprintf("The %s tag does not match the expected format: \"<category>:<value>\"",
			format(r.context, s)), path, r.annotation)
	}
	ok := true
	if !contains([]string{"paradigm", "technique", "construct", "uses"}, category) {
		ok = fail(fmt.Sprintf("The %s tag's category must be one of: `paradigm`, `technique`, `construct` or `uses`",
			format(r.context, s)), path, r.annotation)
	}
	if isBlank(value) {
		ok = fail(fmt.Sprintf("The %s tag's value is a whitespace-only string", format(r.context, s)), path, r.annotation)
	}
	return ok
}

func hasString(data any, key, path string, r rule) bool {
	if has(data, key, path, r) {
		return isString(get(data, key), key, path, r)
	}
	return r.optional
}

// isArrayOfStrings checks that data is an array of non-blank strings.
func isArrayOfStrings(data any, context, path string, r rule) bool {
	elems, isArray := data.([]any)
	switch {
	case isArray:
	case data == nil:
		if r.optional {
			return true
		}
		return fail(fmt.Sprintf("The value of %s is `null`, but it must be an array", q(context)), path, r.annotation)
	default:
		return fail(fmt.Sprintf("The value of %s is not an array", q(context)), path, r.annotation)
	}
	n := len(elems)
	if n == 0 {
		if !r.optional && !r.emptyOK {
			return fail(fmt.Sprintf("The %s array is empty", q(context)), path, r.annotation)
		}
		return true
	}
	if !r.lenOK(n) {
		return fail(r.lenMsg(context, n), path, r.annotation)
	}
	ok := true
	seen := map[string]bool{}
	item := r
	item.context, item.inArray, item.maxChars = "", true, 0
	for _, e := range elems {
		if !isString(e, context, path, item) {
			ok = false
		} else if s, _ := e.(string); r.uniqueValues {
			if seen[s] {
				ok = fail(fmt.Sprintf("The %s array contains duplicate %s values", q(context), q(s)), path, r.annotation)
			}
			seen[s] = true
		}
	}
	return ok
}

func hasArrayOfStrings(data any, key, path string, r rule) bool {
	if has(data, key, path, r) {
		return isArrayOfStrings(get(data, key), joinKey(r.context, key), path, r)
	}
	return r.optional
}

// hasArrayOfFiles checks that data[key] is an array of paths to files in dir.
func hasArrayOfFiles(data any, key, path, dir string, r rule) bool {
	if !has(data, key, path, r) {
		return r.optional
	}
	if !hasArrayOfStrings(data, key, path, rule{context: r.context}) {
		return false
	}
	ok := true
	seen := map[string]bool{}
	for _, e := range get(data, key).([]any) {
		s := e.(string)
		file := paths.Join(dir, s)
		if !paths.FileExists(file) {
			ok = fail(fmt.Sprintf("The %s array contains value %s but %s could not be found",
				q(r.context), q(s), q(file)), path, r.annotation)
		} else if seen[s] {
			ok = fail(fmt.Sprintf("The %s array contains duplicate %s values", q(r.context), q(s)), path, r.annotation)
		}
		seen[s] = true
	}
	return ok
}

type itemCheck func(data any, context, path string) bool

// isArrayOf checks that data is an array, and calls check on each item.
func isArrayOf(data any, context, path string, check itemCheck, r rule) bool {
	elems, isArray := data.([]any)
	switch {
	case isArray:
	case data == nil:
		if r.optional {
			return true
		}
		return fail(fmt.Sprintf("The value of %s is `null`, but it must be an array", q(context)), path, r.annotation)
	default:
		return fail(fmt.Sprintf("The value of %s is not an array", q(context)), path, r.annotation)
	}
	n := len(elems)
	if n == 0 {
		if !r.optional && !r.emptyOK {
			return fail("Array is empty: "+q(context), path, r.annotation)
		}
		return true
	}
	if !r.lenOK(n) {
		return fail(r.lenMsg(context, n), path, r.annotation)
	}
	ok := true
	for _, e := range elems {
		if !check(e, context, path) {
			ok = false
		}
	}
	return ok
}

func hasArrayOf(data any, key, path string, check itemCheck, r rule) bool {
	if has(data, key, path, r) {
		return isArrayOf(get(data, key), joinKey(r.context, key), path, check, r)
	}
	return r.optional
}

func hasBoolean(data any, key, path string, r rule) bool {
	if !has(data, key, path, r) {
		return r.optional
	}
	switch v := get(data, key).(type) {
	case bool:
		return true
	case nil:
		if r.optional {
			return true
		}
		return fail(fmt.Sprintf("The value of %s is `null`, but it must be a bool", format(r.context, key)), path, r.annotation)
	default:
		return fail(fmt.Sprintf("The value of %s is %s, but it must be a bool", format(r.context, key), q(jsonfile.Compact(v))), path, r.annotation)
	}
}

func hasInteger(data any, key, path string, r rule) bool {
	if !has(data, key, path, r) {
		return r.optional
	}
	ctx := format(r.context, key)
	v := get(data, key)
	num, _ := v.(json.Number)
	n, err := num.Int64()
	switch {
	case err == nil:
		if n < int64(r.min) || n > int64(r.max) {
			msg := fmt.Sprintf("The value of %s is %d, but it must be ", ctx, n)
			if r.min == r.max {
				msg += fmt.Sprint(r.min)
			} else {
				msg += fmt.Sprintf("between %d and %d (inclusive)", r.min, r.max)
			}
			return fail(msg, path, r.annotation)
		}
		return true
	case v == nil:
		if r.optional {
			return true
		}
		return fail(fmt.Sprintf("The value of %s is `null`, but it must be an integer", ctx), path, r.annotation)
	default:
		return fail(fmt.Sprintf("The value of %s is %s, but it must be an integer", ctx, q(jsonfile.Compact(v))), path, r.annotation)
	}
}

func hasValidAnalyzerTags(data any, path string) bool {
	const k = "tags"
	if !hasKey(data, k) {
		return true
	}
	if !hasObject(data, k, path, rule{}) {
		return false
	}
	tags := get(data, k)
	r := rule{optional: true, uniqueValues: true, analyzerTag: true}
	ok := allTrue(
		hasArrayOfStrings(tags, "all", path, r),
		hasArrayOfStrings(tags, "any", path, r),
		hasArrayOfStrings(tags, "not", path, r),
	)
	if ok {
		n := 0
		for _, key := range []string{"all", "any"} {
			if hasKey(tags, key) {
				list, _ := get(tags, key).([]any)
				n += len(list)
			}
		}
		if n == 0 {
			return fail("There must be at least one element in the `all` or `any` fields in the `tags` object", path, "")
		}
	}
	return ok
}

func allTrue(checks ...bool) bool {
	for _, c := range checks {
		if !c {
			return false
		}
	}
	return true
}

// dirContains checks that each file exists in dir.
func dirContains(dir string, files ...string) bool {
	if !paths.DirExists(dir) {
		return fail("Missing directory", dir, "")
	}
	ok := true
	for _, f := range files {
		if p := paths.Join(dir, f); !paths.FileExists(p) {
			ok = fail("Missing file", p, "")
		}
	}
	return ok
}

// subdirsContain checks that each file exists in each subdirectory of dir.
func subdirsContain(dir string, files ...string) bool {
	ok := true
	for _, sub := range paths.Subdirs(dir) {
		for _, f := range files {
			if p := paths.Join(sub, f); !paths.FileExists(p) {
				ok = fail("Missing file", p, "")
			}
		}
	}
	return ok
}

// parseJSONFile parses the file at path. If that fails, it prints a problem,
// sets *ok to false and returns false.
func parseJSONFile(path string, ok *bool, allowEmptyArray bool) (any, bool) {
	if !paths.FileExists(path) {
		*ok = fail("Missing file", path, "")
		return nil, false
	}
	data, _ := os.ReadFile(path)
	if isBlank(string(data)) {
		msg := "File is empty"
		if allowEmptyArray {
			msg += ", but must contain at least the empty array, `[]`"
		}
		*ok = fail(msg, path, "")
		return nil, false
	}
	v, err := jsonfile.Parse(data)
	if err != nil {
		*ok = fail("JSON parsing error", path+": "+err.Error(), "")
		return nil, false
	}
	return v, true
}

// IsUUIDv4 reports whether s is a lowercase version 4 UUID.
func IsUUIDv4(s string) bool {
	if len(s) != 36 {
		return false
	}
	for i := 0; i < 36; i++ {
		c := s[i]
		switch i {
		case 8, 13, 18, 23:
			if c != '-' {
				return false
			}
		case 14:
			if c != '4' {
				return false
			}
		case 19:
			if !strings.ContainsRune("89ab", rune(c)) {
				return false
			}
		default:
			if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'f') {
				return false
			}
		}
	}
	return true
}

// Placeholders returns the names in each "%{name}" in s.
func Placeholders(s string) []string {
	var result []string
	for {
		start := strings.Index(s, "%{")
		if start < 0 {
			return result
		}
		end := strings.IndexByte(s[start+2:], '}')
		if end < 0 {
			return result
		}
		result = append(result, s[start+2:start+2+end])
		s = s[start+2+end+1:]
	}
}

// IsFilesPattern reports whether s is non-blank and uses only the allowed
// placeholders.
func IsFilesPattern(s string) bool {
	if isBlank(s) {
		return false
	}
	for _, p := range Placeholders(s) {
		if !contains(filesPlaceholders, p) {
			return false
		}
	}
	return true
}

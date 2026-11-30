package paths

import "testing"

func TestJoin(t *testing.T) {
	for _, tc := range []struct{ a, b, want string }{
		{".", "config.json", "./config.json"},
		{"./", "config.json", "./config.json"},
		{"foo/", "config.json", "foo/config.json"},
		{"foo//", "/config.json", "foo/config.json"},
		{"../foo", "../bar", "../bar"},
		{"foo/./bar", "x", "foo/bar/x"},
		{"/a/b/..", "c", "/a/c"},
		{"a", "./b", "a/b"},
		{"", "b", "b"},
		{"a", "", "a"},
		{"usr", "lib/", "usr/lib/"},
		{"usr/", "", "usr/"},
		{"", "/lib", "/lib"},
	} {
		if got := Join(tc.a, tc.b); got != tc.want {
			t.Errorf("Join(%q, %q) = %q, want %q", tc.a, tc.b, got, tc.want)
		}
	}
}

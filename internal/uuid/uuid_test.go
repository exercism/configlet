package uuid

import (
	"regexp"
	"testing"
)

func TestNew(t *testing.T) {
	const n = 100_000
	pattern := regexp.MustCompile(`^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`)
	seen := map[string]bool{}
	for range n {
		u := New()
		if !pattern.MatchString(u) {
			t.Fatalf("%s is not a version 4 UUID", u)
		}
		seen[u] = true
	}
	if len(seen) != n {
		t.Errorf("got %d distinct UUIDs, want %d", len(seen), n)
	}
}

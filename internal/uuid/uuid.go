// Package uuid generates version 4 UUIDs.
package uuid

import (
	"crypto/rand"
	"fmt"
	"strings"

	"github.com/exercism/configlet/internal/ui"
)

// New returns a random version 4 UUID.
func New() string {
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		ui.Fatal("uuid: error: failed to read from the system CSPRNG")
	}
	b[6] = b[6]&0x0f | 0x40 // Version 4
	b[8] = b[8]&0x3f | 0x80 // Variant 1
	return fmt.Sprintf("%x-%x-%x-%x-%x", b[0:4], b[4:6], b[6:8], b[8:10], b[10:])
}

// Print writes n UUIDs to stdout, up to a limit of 1000.
func Print(n int) {
	const limit = 1000
	if n > limit {
		ui.LogNormal(fmt.Sprintf("The UUID output limit is %d, but %d UUIDs were requested.", limit, n))
		ui.LogNormal(fmt.Sprintf("Outputting %d UUIDs:", limit))
		n = limit
	}
	var b strings.Builder
	for range n {
		b.WriteString(New() + "\n")
	}
	fmt.Fprint(ui.Stdout, b.String())
}

// Configlet is the official tool for managing Exercism language track
// repositories.
package main

import (
	"embed"
	"os"
	"os/signal"
	"strings"
	"syscall"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/create"
	"github.com/exercism/configlet/internal/format"
	"github.com/exercism/configlet/internal/generate"
	"github.com/exercism/configlet/internal/info"
	"github.com/exercism/configlet/internal/lint"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/sync"
	"github.com/exercism/configlet/internal/ui"
	"github.com/exercism/configlet/internal/uuid"
)

//go:embed configlet.version
var version string

//go:embed completions
var completions embed.FS

func main() {
	go func() {
		c := make(chan os.Signal, 1)
		signal.Notify(c, syscall.SIGTERM)
		<-c
		ui.Exit(0)
	}()

	conf := cli.Parse(os.Args[1:], strings.TrimSpace(version))
	ui.Level = conf.Verbosity

	switch conf.Command {
	case cli.Completion:
		script, _ := completions.ReadFile("completions/configlet." + conf.Shell)
		ui.Stdout.Write(script)
	case cli.Config:
		ui.Echo(probspecs.CacheDir())
	case cli.Create:
		create.Create(&conf)
	case cli.Fmt:
		format.Fmt(&conf)
	case cli.Generate:
		generate.Generate(&conf)
	case cli.Info:
		info.Info(&conf)
	case cli.Lint:
		lint.Lint(conf.TrackDir)
	case cli.Sync:
		sync.Sync(&conf)
	case cli.Uuid:
		uuid.Print(conf.Num)
	}
	ui.Exit(0)
}

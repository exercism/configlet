import std/[os, osproc, strformat, strutils, unittest]
import "."/[binary_helpers]

proc main =
  suite "config":
    test "--problem-specifications-directory prints the cache path":
      let expected = getCacheDir() / "exercism" / "configlet" /
                     "problem-specifications"
      execAndCheck(0, &"{binaryPath} config --problem-specifications-directory",
                   &"{expected}\n")
    test "an option is required":
      let (outp, exitCode) = execCmdEx(&"{binaryPath} config")
      check:
        outp.contains("Please choose an option. The available options for " &
                      "'config' are:")
        outp.contains("\n      --problem-specifications-directory")
        exitCode == 1
    test "an invalid option produces an error":
      let (outp, exitCode) = execCmdEx(&"{binaryPath} config --offline")
      check:
        outp.contains("invalid option for 'config': '--offline'")
        exitCode == 1

main()
{.used.}

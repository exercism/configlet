import ".."/[cli, sync/probspecs]

proc config*(conf: Conf) =
  if conf.action.probSpecsDir:
    echo ProbSpecsDir.cacheDir().string

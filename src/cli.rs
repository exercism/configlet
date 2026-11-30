//! Parsing the command line.

use crate::log;
use std::collections::BTreeSet;
use std::io::Write;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Nil,
    Bash,
    Fish,
    Zsh,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verbosity {
    Quiet,
    #[default]
    Normal,
    Detailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncKind {
    Docs,
    Filepaths,
    Metadata,
    Tests,
}

impl SyncKind {
    pub const ALL: [SyncKind; 4] = [
        SyncKind::Docs,
        SyncKind::Filepaths,
        SyncKind::Metadata,
        SyncKind::Tests,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            SyncKind::Docs => "docs",
            SyncKind::Filepaths => "filepaths",
            SyncKind::Metadata => "metadata",
            SyncKind::Tests => "tests",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TestsMode {
    #[default]
    Choose,
    Include,
    Exclude,
}

#[derive(Clone, Debug, Default)]
pub struct CreateOptions {
    pub approach: String,
    pub article: String,
    pub practice_exercise: String,
    pub concept_exercise: String,
    pub exercise: String,
    pub offline: bool,
    pub author: String,
    pub difficulty: Option<i64>,
}

/// The options shared by `fmt` and `generate`.
#[derive(Clone, Debug, Default)]
pub struct UpdateOptions {
    pub exercise: String,
    pub update: bool,
    pub yes: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SyncOptions {
    pub exercise: String,
    pub offline: bool,
    pub update: bool,
    pub yes: bool,
    pub scope: BTreeSet<SyncKind>,
    pub tests: TestsMode,
}

#[derive(Clone, Debug)]
pub enum Action {
    Nil,
    Completion(Shell),
    Config { prob_specs_dir: bool },
    Create(CreateOptions),
    Fmt(UpdateOptions),
    Generate(UpdateOptions),
    Info { offline: bool },
    Lint,
    Sync(SyncOptions),
    Uuid(u64),
}

impl Action {
    fn name(&self) -> &'static str {
        match self {
            Action::Nil => "nil",
            Action::Completion(_) => "completion",
            Action::Config { .. } => "config",
            Action::Create(_) => "create",
            Action::Fmt(_) => "fmt",
            Action::Generate(_) => "generate",
            Action::Info { .. } => "info",
            Action::Lint => "lint",
            Action::Sync(_) => "sync",
            Action::Uuid(_) => "uuid",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Conf {
    pub action: Action,
    pub track_dir: String,
    pub verbosity: Verbosity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opt {
    Help,
    Version,
    TrackDir,
    Verbosity,
    Approach,
    Article,
    ConceptExercise,
    PracticeExercise,
    Author,
    Difficulty,
    Shell,
    ProbSpecsDir,
    Exercise,
    Update,
    Yes,
    Offline,
    Docs,
    Filepaths,
    Metadata,
    Tests,
    Num,
}

/// Each option, with its long name (lowercase, without dashes), and its short
/// name (if any).
const OPTS: [(Opt, &str, Option<char>); 21] = [
    (Opt::Help, "help", Some('h')),
    (Opt::Version, "version", None),
    (Opt::TrackDir, "trackdir", Some('t')),
    (Opt::Verbosity, "verbosity", Some('v')),
    (Opt::Approach, "approach", None),
    (Opt::Article, "article", None),
    (Opt::ConceptExercise, "conceptexercise", None),
    (Opt::PracticeExercise, "practiceexercise", None),
    (Opt::Author, "author", Some('a')),
    (Opt::Difficulty, "difficulty", Some('d')),
    (Opt::Shell, "shell", Some('s')),
    (Opt::ProbSpecsDir, "problemspecificationsdirectory", None),
    (Opt::Exercise, "exercise", Some('e')),
    (Opt::Update, "update", Some('u')),
    (Opt::Yes, "yes", Some('y')),
    (Opt::Offline, "offline", Some('o')),
    (Opt::Docs, "docs", None),
    (Opt::Filepaths, "filepaths", None),
    (Opt::Metadata, "metadata", None),
    (Opt::Tests, "tests", None),
    (Opt::Num, "num", Some('n')),
];

/// The options that take no value.
const NO_VAL: [Opt; 9] = [
    Opt::Help,
    Opt::Version,
    Opt::Update,
    Opt::Yes,
    Opt::Offline,
    Opt::Docs,
    Opt::Filepaths,
    Opt::Metadata,
    Opt::ProbSpecsDir,
];

fn long_no_vals() -> impl Iterator<Item = &'static str> {
    OPTS.iter()
        .filter(|(o, _, _)| NO_VAL.contains(o))
        .map(|(_, long, _)| *long)
}

fn short_no_vals() -> impl Iterator<Item = char> {
    OPTS.iter()
        .filter(|(o, _, _)| NO_VAL.contains(o))
        .filter_map(|(_, _, short)| *short)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Short,
    Long,
}

/// One token from the command line.
enum Token {
    Argument(String),
    Option(Kind, String, String),
}

/// Splits command line parameters into arguments and options. This follows
/// the rules of the `parseopt3` Nim module, as patched by configlet:
/// - A short option takes its value from the rest of its parameter, or from
///   the next parameter (even one that starts with `-`), unless it is a
///   short option that takes no value. Short options may be combined.
/// - A long option takes its value after `=` or `:`, or from the next
///   parameter if that does not start with `-`, unless it is a long option
///   that takes no value.
/// - Everything after `--` is an argument.
fn tokenize(params: &[String]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut pos = 0;
    let mut opts_done = false;
    while pos < params.len() {
        let p = &params[pos];
        pos += 1;
        if !p.starts_with('-') || opts_done || p == "-" {
            tokens.push(Token::Argument(p.clone()));
        } else if p == "--" {
            opts_done = true;
        } else if let Some(rest) = p.strip_prefix("--") {
            if let Some(sep) = rest.find(['=', ':']).filter(|&i| i > 0) {
                tokens.push(Token::Option(
                    Kind::Long,
                    rest[..sep].into(),
                    rest[sep + 1..].into(),
                ));
            } else if takes_no_value(rest) {
                tokens.push(Token::Option(Kind::Long, rest.into(), String::new()));
            } else if pos < params.len() && !params[pos].starts_with('-') {
                tokens.push(Token::Option(Kind::Long, rest.into(), params[pos].clone()));
                pos += 1;
            } else {
                tokens.push(Token::Option(Kind::Long, rest.into(), String::new()));
            }
        } else {
            let chars = p.char_indices().skip(1).peekable();
            for (i, c) in chars {
                let rest = &p[i + c.len_utf8()..];
                let key = c.to_string();
                if let Some(val) = rest.strip_prefix(['=', ':']) {
                    tokens.push(Token::Option(Kind::Short, key, val.into()));
                    break;
                } else if c == '_' || short_no_vals().any(|s| s == c) {
                    tokens.push(Token::Option(Kind::Short, key, String::new()));
                } else if !rest.is_empty() {
                    tokens.push(Token::Option(Kind::Short, key, rest.into()));
                    break;
                } else if pos < params.len() {
                    tokens.push(Token::Option(Kind::Short, key, params[pos].clone()));
                    pos += 1;
                } else {
                    tokens.push(Token::Option(Kind::Short, key, String::new()));
                }
            }
        }
    }
    tokens
}

/// Lowercases `s` after its first character, and removes `-` and `_` after
/// its first character.
fn option_normalize(s: &str) -> String {
    let mut chars = s.chars();
    let first = chars.next().into_iter();
    first
        .chain(
            chars
                .filter(|c| !matches!(c, '-' | '_'))
                .map(|c| c.to_ascii_lowercase()),
        )
        .collect()
}

/// Returns true if the long option `key` takes no value. A unique prefix of
/// such an option also takes no value.
fn takes_no_value(key: &str) -> bool {
    let n = option_normalize(key);
    let matches: Vec<&str> = long_no_vals().filter(|k| k.starts_with(&n)).collect();
    matches.len() == 1 || matches.contains(&n.as_str())
}

/// Removes underscores after the first character, as Nim's `parseEnum` does
/// when it compares strings.
fn ident_normalize(s: &str) -> String {
    s.chars()
        .enumerate()
        .filter(|&(i, c)| i == 0 || c != '_')
        .map(|(_, c)| c)
        .collect()
}

fn format_opt(kind: Kind, key: &str, val: &str) -> String {
    let prefix = if kind == Kind::Short { "-" } else { "--" };
    if val.is_empty() {
        format!("'{prefix}{key}'")
    } else {
        format!("'{prefix}{key}': '{val}'")
    }
}

fn first_line_len(s: &str) -> usize {
    s.find('\n').unwrap_or(s.len())
}

pub fn help_text() -> String {
    format!("configlet {VERSION}\n{}", include_str!("help.txt"))
}

pub fn show_help(exit_code: i32) -> ! {
    let help = help_text();
    if exit_code == 0 {
        print!("{help}");
        let _ = std::io::stdout().flush();
    } else {
        eprint!("\n{}\n\n{help}", "-".repeat(first_line_len(&help)));
    }
    std::process::exit(exit_code)
}

/// Writes an error message to stderr, followed by the help message, and exits with 1.
pub fn show_error(msg: &str) -> ! {
    write_error(msg);
    show_help(1)
}

/// Writes an error message to stderr, and exits with 1.
pub fn show_error_without_help(msg: &str) -> ! {
    write_error(msg);
    std::process::exit(1)
}

fn write_error(msg: &str) {
    let prefix = log::red_stderr("Error: ");
    eprintln!("{prefix}{msg}");
}

/// Parses `val` as one of `values`, accepting any case, and the first letter
/// of a value.
fn parse_val<T: Copy>(kind: Kind, key: &str, val: &str, values: &[(&str, T)]) -> T {
    let mut v = val.to_ascii_lowercase();
    if v.len() == 1
        && let Some((name, _)) = values.iter().find(|(name, _)| name.starts_with(&v))
    {
        v = name.to_string();
    }
    let normalized = ident_normalize(&v);
    match values.iter().find(|(name, _)| *name == normalized) {
        Some((_, t)) => *t,
        None => show_error(&format!("invalid value for {}", format_opt(kind, key, val))),
    }
}

fn parse_option(kind: Kind, key: &str, val: &str) -> Opt {
    let mut normalized: String = key
        .chars()
        .filter(|c| !matches!(c, '-' | '_'))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if normalized.chars().count() == 1 {
        let c = normalized.chars().next();
        if let Some((_, long, _)) = OPTS.iter().find(|(_, _, short)| *short == c) {
            normalized = long.to_string();
        }
    }
    match OPTS.iter().find(|(_, long, _)| *long == normalized) {
        Some(&(opt, _, _)) => {
            if val.is_empty() && !NO_VAL.contains(&opt) && opt != Opt::Tests {
                show_error(&format!(
                    "{} was given without a value",
                    format_opt(kind, key, "")
                ));
            }
            opt
        }
        None => {
            if normalized == "p" || normalized == "probspecsdir" {
                eprintln!(
                    "The --prob-specs-dir option was removed in configlet 4.0.0-beta.1 (April 2022).\n\
                     A plain `configlet sync` now caches the cloned problem-specifications in your\n\
                     user's cache directory - there is no longer an option to configure the location.\n\
                     Performing an offline sync now requires only one option (--offline), but you\n\
                     must first run a `configlet sync` command without --offline at least once on\n\
                     your machine."
                );
            }
            show_error(&format!("invalid option: {}", format_opt(kind, key, "")))
        }
    }
}

fn parse_action(key: &str) -> Action {
    let lower = key.to_ascii_lowercase();
    if lower == "help" {
        show_help(0);
    }
    match ident_normalize(&lower).as_str() {
        "nil" => Action::Nil,
        "completion" => Action::Completion(Shell::Nil),
        "config" => Action::Config {
            prob_specs_dir: false,
        },
        "create" => Action::Create(CreateOptions::default()),
        "fmt" => Action::Fmt(UpdateOptions::default()),
        "generate" => Action::Generate(UpdateOptions::default()),
        "info" => Action::Info { offline: false },
        "lint" => Action::Lint,
        "sync" => Action::Sync(SyncOptions::default()),
        "uuid" => Action::Uuid(1),
        _ if lower == "format" => {
            show_error(&format!("invalid command: '{key}'\nDid you mean 'fmt'?"))
        }
        _ => show_error(&format!("invalid command: '{key}'")),
    }
}

/// Parses leading digits (ignoring underscores after a digit), saturating at
/// the maximum. Returns `None` if `s` does not start with a digit.
fn parse_saturated_natural(s: &str) -> Option<u64> {
    if !s.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut n: u64 = 0;
    for c in s.chars().take_while(|c| c.is_ascii_digit() || *c == '_') {
        if let Some(d) = c.to_digit(10) {
            n = n
                .saturating_mul(10)
                .saturating_add(d as u64)
                .min(i64::MAX as u64);
        }
    }
    Some(n)
}

impl Conf {
    fn handle_option(&mut self, kind: Kind, key: &str, val: &str) {
        let opt = parse_option(kind, key, val);
        match opt {
            Opt::Help => show_help(0),
            Opt::Version => {
                println!("{VERSION}");
                std::process::exit(0)
            }
            Opt::TrackDir => {
                self.track_dir = val.to_string();
                return;
            }
            Opt::Verbosity => {
                use Verbosity::*;
                self.verbosity = parse_val(
                    kind,
                    key,
                    val,
                    &[("quiet", Quiet), ("normal", Normal), ("detailed", Detailed)],
                );
                return;
            }
            _ => (),
        }
        let handled = match (&mut self.action, opt) {
            (Action::Completion(shell), Opt::Shell) => {
                use Shell::*;
                *shell = parse_val(
                    kind,
                    key,
                    val,
                    &[("nil", Nil), ("bash", Bash), ("fish", Fish), ("zsh", Zsh)],
                );
                true
            }
            (Action::Config { prob_specs_dir }, Opt::ProbSpecsDir) => {
                *prob_specs_dir = true;
                true
            }
            (Action::Create(c), _) => {
                match opt {
                    Opt::Approach => c.approach = val.into(),
                    Opt::Article => c.article = val.into(),
                    Opt::Exercise => c.exercise = val.into(),
                    Opt::ConceptExercise => c.concept_exercise = val.into(),
                    Opt::PracticeExercise => c.practice_exercise = val.into(),
                    Opt::Offline => c.offline = true,
                    Opt::Author => c.author = val.into(),
                    Opt::Difficulty => match parse_saturated_natural(val) {
                        Some(n @ 1..=10) => c.difficulty = Some(n as i64),
                        _ => show_error(&format!(
                            "value for {} is not between  1 to 10: {val}",
                            format_opt(kind, key, "")
                        )),
                    },
                    _ => (),
                }
                matches!(
                    opt,
                    Opt::Approach
                        | Opt::Article
                        | Opt::Exercise
                        | Opt::ConceptExercise
                        | Opt::PracticeExercise
                        | Opt::Offline
                        | Opt::Author
                        | Opt::Difficulty
                )
            }
            (Action::Fmt(o) | Action::Generate(o), _) => {
                match opt {
                    Opt::Exercise => o.exercise = val.into(),
                    Opt::Update => o.update = true,
                    Opt::Yes => o.yes = true,
                    _ => (),
                }
                matches!(opt, Opt::Exercise | Opt::Update | Opt::Yes)
            }
            (Action::Info { offline }, Opt::Offline) => {
                *offline = true;
                true
            }
            (Action::Sync(s), _) => {
                match opt {
                    Opt::Exercise => s.exercise = val.into(),
                    Opt::Update => s.update = true,
                    Opt::Yes => s.yes = true,
                    Opt::Offline => s.offline = true,
                    Opt::Tests => {
                        s.tests = if val.is_empty() {
                            TestsMode::Choose
                        } else {
                            use TestsMode::*;
                            parse_val(
                                kind,
                                key,
                                val,
                                &[
                                    ("choose", Choose),
                                    ("include", Include),
                                    ("exclude", Exclude),
                                ],
                            )
                        };
                        s.scope.insert(SyncKind::Tests);
                    }
                    Opt::Docs => drop(s.scope.insert(SyncKind::Docs)),
                    Opt::Filepaths => drop(s.scope.insert(SyncKind::Filepaths)),
                    Opt::Metadata => drop(s.scope.insert(SyncKind::Metadata)),
                    _ => (),
                }
                matches!(
                    opt,
                    Opt::Exercise
                        | Opt::Update
                        | Opt::Yes
                        | Opt::Offline
                        | Opt::Tests
                        | Opt::Docs
                        | Opt::Filepaths
                        | Opt::Metadata
                )
            }
            (Action::Uuid(num), Opt::Num) => {
                match parse_saturated_natural(val) {
                    Some(n) if n >= 1 => *num = n,
                    _ => show_error(&format!(
                        "value for {} is not a positive integer: {val}",
                        format_opt(kind, key, "")
                    )),
                }
                true
            }
            _ => false,
        };
        if !handled {
            let opt = format_opt(kind, key, "");
            match self.action {
                Action::Nil => show_error(&format!("invalid global option: {opt}")),
                _ => show_error(&format!(
                    "invalid option for '{}': {opt}",
                    self.action.name()
                )),
            }
        }
    }
}

/// Parses the given command line parameters. Exits on invalid input, or
/// after showing the help or version.
pub fn parse(params: &[String]) -> Conf {
    let mut conf = Conf {
        action: Action::Nil,
        track_dir: current_dir(),
        verbosity: Verbosity::Normal,
    };
    for token in tokenize(params) {
        match token {
            Token::Argument(arg) => {
                if let Action::Nil = conf.action {
                    conf.action = parse_action(&arg);
                } else {
                    show_error(&format!(
                        "invalid argument for command '{}': '{arg}'",
                        conf.action.name()
                    ));
                }
            }
            Token::Option(kind, key, val) => conf.handle_option(kind, &key, &val),
        }
    }
    match &mut conf.action {
        Action::Nil => show_help(0),
        Action::Completion(Shell::Nil) => {
            show_error("Please choose a shell. For example: `configlet completion -s bash`")
        }
        Action::Config {
            prob_specs_dir: false,
        } => show_error(
            "Please choose an option. The available options for 'config' are:\n      \
             --problem-specifications-directory",
        ),
        Action::Sync(s) if s.scope.is_empty() => s.scope = SyncKind::ALL.into(),
        _ => (),
    }
    conf
}

pub fn current_dir() -> String {
    std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_opt_examples() {
        assert_eq!(format_opt(Kind::Short, "h", ""), "'-h'");
        assert_eq!(format_opt(Kind::Long, "help", ""), "'--help'");
        assert_eq!(format_opt(Kind::Short, "v", "quiet"), "'-v': 'quiet'");
    }

    #[test]
    fn long_option_with_optional_value() {
        let params: Vec<String> = ["--tests", "-e", "bob"].map(String::from).into();
        let tokens = tokenize(&params);
        assert!(
            matches!(&tokens[0], Token::Option(Kind::Long, k, v) if k == "tests" && v.is_empty())
        );
        assert!(matches!(&tokens[1], Token::Option(Kind::Short, k, v) if k == "e" && v == "bob"));
    }

    #[test]
    fn short_option_takes_next_param_even_with_dash() {
        let params: Vec<String> = ["-v", "-u"].map(String::from).into();
        let tokens = tokenize(&params);
        assert!(matches!(&tokens[0], Token::Option(Kind::Short, k, v) if k == "v" && v == "-u"));
    }
}

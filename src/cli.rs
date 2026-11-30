//! Parsing the command line.

use crate::error::{Error, Result};
use std::collections::BTreeSet;
use std::io::Write;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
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
    Help,
    Version,
    Completion(Option<Shell>),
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
            Action::Help => "help",
            Action::Version => "version",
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

/// Each option, with its long name (lowercase, without dashes), its short
/// name (if any), and whether it takes a value.
const OPTS: [(Opt, &str, Option<char>, bool); 21] = [
    (Opt::Help, "help", Some('h'), false),
    (Opt::Version, "version", None, false),
    (Opt::TrackDir, "trackdir", Some('t'), true),
    (Opt::Verbosity, "verbosity", Some('v'), true),
    (Opt::Approach, "approach", None, true),
    (Opt::Article, "article", None, true),
    (Opt::ConceptExercise, "conceptexercise", None, true),
    (Opt::PracticeExercise, "practiceexercise", None, true),
    (Opt::Author, "author", Some('a'), true),
    (Opt::Difficulty, "difficulty", Some('d'), true),
    (Opt::Shell, "shell", Some('s'), true),
    (
        Opt::ProbSpecsDir,
        "problemspecificationsdirectory",
        None,
        false,
    ),
    (Opt::Exercise, "exercise", Some('e'), true),
    (Opt::Update, "update", Some('u'), false),
    (Opt::Yes, "yes", Some('y'), false),
    (Opt::Offline, "offline", Some('o'), false),
    (Opt::Docs, "docs", None, false),
    (Opt::Filepaths, "filepaths", None, false),
    (Opt::Metadata, "metadata", None, false),
    (Opt::Tests, "tests", None, true),
    (Opt::Num, "num", Some('n'), true),
];

fn takes_no_value_short(c: char) -> bool {
    OPTS.iter()
        .any(|&(_, _, short, takes_value)| short == Some(c) && !takes_value)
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
                } else if c == '_' || takes_no_value_short(c) {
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
    let matches: Vec<&str> = OPTS
        .iter()
        .filter(|&&(_, long, _, takes_value)| !takes_value && long.starts_with(&n))
        .map(|&(_, long, _, _)| long)
        .collect();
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

fn help_text() -> String {
    format!("configlet {VERSION}\n{}", include_str!("help.txt"))
}

pub fn show_help() {
    print!("{}", help_text());
    let _ = std::io::stdout().flush();
}

/// Writes a line of dashes and the help to stderr, after an error message.
pub fn show_help_on_stderr() {
    let help = help_text();
    let first_line_len = help.find('\n').unwrap_or(help.len());
    eprint!("\n{}\n\n{help}", "-".repeat(first_line_len));
}

/// Parses `val` as one of `values`, accepting any case, and the first letter
/// of a value.
fn parse_val<T: Copy>(kind: Kind, key: &str, val: &str, values: &[(&str, T)]) -> Result<T> {
    let mut v = val.to_ascii_lowercase();
    if v.len() == 1
        && let Some((name, _)) = values.iter().find(|(name, _)| name.starts_with(&v))
    {
        v = name.to_string();
    }
    let normalized = ident_normalize(&v);
    match values.iter().find(|(name, _)| *name == normalized) {
        Some((_, t)) => Ok(*t),
        None => Err(Error::Usage(format!(
            "invalid value for {}",
            format_opt(kind, key, val)
        ))),
    }
}

fn parse_option(kind: Kind, key: &str, val: &str) -> Result<Opt> {
    let mut normalized: String = key
        .chars()
        .filter(|c| !matches!(c, '-' | '_'))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if normalized.chars().count() == 1 {
        let c = normalized.chars().next();
        if let Some((_, long, _, _)) = OPTS.iter().find(|(_, _, short, _)| *short == c) {
            normalized = long.to_string();
        }
    }
    match OPTS.iter().find(|(_, long, _, _)| *long == normalized) {
        Some(&(Opt::Tests, ..)) => Ok(Opt::Tests),
        Some(&(_, _, _, true)) if val.is_empty() => Err(Error::Usage(format!(
            "{} was given without a value",
            format_opt(kind, key, "")
        ))),
        Some(&(opt, ..)) => Ok(opt),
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
            Err(Error::Usage(format!(
                "invalid option: {}",
                format_opt(kind, key, "")
            )))
        }
    }
}

/// Parses a command name. Returns `None` for `nil`, which means no command.
fn parse_action(key: &str) -> Result<Option<Action>> {
    let lower = key.to_ascii_lowercase();
    if lower == "help" {
        return Ok(Some(Action::Help));
    }
    Ok(Some(match ident_normalize(&lower).as_str() {
        "nil" => return Ok(None),
        "completion" => Action::Completion(None),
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
            return Err(Error::Usage(format!(
                "invalid command: '{key}'\nDid you mean 'fmt'?"
            )));
        }
        _ => return Err(Error::Usage(format!("invalid command: '{key}'"))),
    }))
}

/// Parses leading digits (ignoring underscores after a digit), saturating at
/// the maximum. Returns `None` if `s` does not start with a digit.
fn parse_saturated_natural(s: &str) -> Option<u64> {
    if !s.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let digits = s.chars().take_while(|c| c.is_ascii_digit() || *c == '_');
    Some(digits.filter_map(|c| c.to_digit(10)).fold(0, |n: u64, d| {
        n.saturating_mul(10)
            .saturating_add(d.into())
            .min(i64::MAX as u64)
    }))
}

/// The command line as it is parsed. `action` is `None` until the command is known.
struct Parser {
    action: Option<Action>,
    track_dir: String,
    verbosity: Verbosity,
}

impl Parser {
    fn option(&mut self, kind: Kind, key: &str, val: &str) -> Result {
        let opt = parse_option(kind, key, val)?;
        let invalid = |requirement: &str| {
            Error::Usage(format!(
                "value for {} is not {requirement}: {val}",
                format_opt(kind, key, "")
            ))
        };
        match (&mut self.action, opt) {
            (_, Opt::Help) => self.action = Some(Action::Help),
            (_, Opt::Version) => self.action = Some(Action::Version),
            (_, Opt::TrackDir) => self.track_dir = val.into(),
            (_, Opt::Verbosity) => {
                use Verbosity::*;
                let values = [("quiet", Quiet), ("normal", Normal), ("detailed", Detailed)];
                self.verbosity = parse_val(kind, key, val, &values)?;
            }
            (Some(Action::Completion(shell)), Opt::Shell) => {
                use Shell::*;
                let values = [
                    ("nil", None),
                    ("bash", Some(Bash)),
                    ("fish", Some(Fish)),
                    ("zsh", Some(Zsh)),
                ];
                *shell = parse_val(kind, key, val, &values)?;
            }
            (Some(Action::Config { prob_specs_dir }), Opt::ProbSpecsDir) => *prob_specs_dir = true,
            (Some(Action::Create(c)), Opt::Approach) => c.approach = val.into(),
            (Some(Action::Create(c)), Opt::Article) => c.article = val.into(),
            (Some(Action::Create(c)), Opt::Exercise) => c.exercise = val.into(),
            (Some(Action::Create(c)), Opt::ConceptExercise) => c.concept_exercise = val.into(),
            (Some(Action::Create(c)), Opt::PracticeExercise) => c.practice_exercise = val.into(),
            (Some(Action::Create(c)), Opt::Offline) => c.offline = true,
            (Some(Action::Create(c)), Opt::Author) => c.author = val.into(),
            (Some(Action::Create(c)), Opt::Difficulty) => match parse_saturated_natural(val) {
                Some(n @ 1..=10) => c.difficulty = Some(n as i64),
                _ => return Err(invalid("between  1 to 10")),
            },
            (Some(Action::Fmt(o) | Action::Generate(o)), Opt::Exercise) => o.exercise = val.into(),
            (Some(Action::Fmt(o) | Action::Generate(o)), Opt::Update) => o.update = true,
            (Some(Action::Fmt(o) | Action::Generate(o)), Opt::Yes) => o.yes = true,
            (Some(Action::Info { offline }), Opt::Offline) => *offline = true,
            (Some(Action::Sync(s)), Opt::Exercise) => s.exercise = val.into(),
            (Some(Action::Sync(s)), Opt::Update) => s.update = true,
            (Some(Action::Sync(s)), Opt::Yes) => s.yes = true,
            (Some(Action::Sync(s)), Opt::Offline) => s.offline = true,
            (Some(Action::Sync(s)), Opt::Tests) => {
                use TestsMode::*;
                let values = [
                    ("choose", Choose),
                    ("include", Include),
                    ("exclude", Exclude),
                ];
                s.tests = match val {
                    "" => Choose,
                    _ => parse_val(kind, key, val, &values)?,
                };
                s.scope.insert(SyncKind::Tests);
            }
            (Some(Action::Sync(s)), Opt::Docs) => drop(s.scope.insert(SyncKind::Docs)),
            (Some(Action::Sync(s)), Opt::Filepaths) => drop(s.scope.insert(SyncKind::Filepaths)),
            (Some(Action::Sync(s)), Opt::Metadata) => drop(s.scope.insert(SyncKind::Metadata)),
            (Some(Action::Uuid(num)), Opt::Num) => match parse_saturated_natural(val) {
                Some(n) if n >= 1 => *num = n,
                _ => return Err(invalid("a positive integer")),
            },
            (None, _) => {
                let opt = format_opt(kind, key, "");
                return Err(Error::Usage(format!("invalid global option: {opt}")));
            }
            (Some(action), _) => {
                let opt = format_opt(kind, key, "");
                let name = action.name();
                return Err(Error::Usage(format!("invalid option for '{name}': {opt}")));
            }
        }
        Ok(())
    }
}

/// Parses the given command line parameters. A `--help` or `--version`
/// option ends the parsing.
pub fn parse(params: &[String]) -> Result<Conf> {
    let mut p = Parser {
        action: None,
        track_dir: current_dir(),
        verbosity: Verbosity::Normal,
    };
    for token in tokenize(params) {
        match token {
            Token::Argument(arg) => match &p.action {
                None => p.action = parse_action(&arg)?,
                Some(action) => {
                    return Err(Error::Usage(format!(
                        "invalid argument for command '{}': '{arg}'",
                        action.name()
                    )));
                }
            },
            Token::Option(kind, key, val) => p.option(kind, &key, &val)?,
        }
        if let Some(Action::Help | Action::Version) = p.action {
            break;
        }
    }
    let action = match p.action {
        None => Action::Help,
        Some(Action::Completion(None)) => {
            return Err(Error::Usage(
                "Please choose a shell. For example: `configlet completion -s bash`".into(),
            ));
        }
        Some(Action::Config {
            prob_specs_dir: false,
        }) => {
            return Err(Error::Usage(
                "Please choose an option. The available options for 'config' are:\n      \
                 --problem-specifications-directory"
                    .into(),
            ));
        }
        Some(Action::Sync(mut s)) if s.scope.is_empty() => {
            s.scope = SyncKind::ALL.into();
            Action::Sync(s)
        }
        Some(action) => action,
    };
    Ok(Conf {
        action,
        track_dir: p.track_dir,
        verbosity: p.verbosity,
    })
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

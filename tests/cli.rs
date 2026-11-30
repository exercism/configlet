//! Tests of the command line interface of the configlet binary.

mod common;

use common::*;

const USAGE_START: &str = "Usage:\n  configlet [global-options] <command> [command-options]";

#[test]
fn invalid_command() {
    for bad in [
        "h", "halp", "-", "_", "__", "foo", "FOO", "f-o-o", "f_o_o", "f--o",
    ] {
        check_contains(1, bad, &format!("invalid command: '{bad}'"));
    }
}

#[test]
fn invalid_argument_for_sync() {
    for bad in [
        "h", "halp", "-", "_", "__", "foo", "FOO", "f-o-o", "f_o_o", "f--o",
    ] {
        check_contains(
            1,
            &format!("sync {bad}"),
            &format!("invalid argument for command 'sync': '{bad}'"),
        );
    }
}

#[test]
fn invalid_option() {
    for bad in ["--halp", "--updatee"] {
        check_contains(1, bad, &format!("invalid option: '{bad}'"));
        check_contains(
            1,
            &format!("sync {bad}"),
            &format!("invalid option: '{bad}'"),
        );
    }
}

#[test]
fn invalid_value() {
    let cases = [
        ("--verbosity", "foo"),
        ("--verbosity", "f"),
        ("-v", "foo"),
        ("-v", "f"),
        ("-v", "--update"),
        ("-v", "-u"),
        ("-v", "-t=foo"),
        ("-v", "--verbosity"),
    ];
    for (option, bad) in cases {
        for sep in [" ", "=", ":"] {
            check_contains(
                1,
                &format!("sync {option}{sep}{bad}"),
                &format!("invalid value for '{option}': '{bad}'"),
            );
        }
    }
}

#[test]
fn valid_option_given_to_wrong_command() {
    for (command, opt, val) in [
        ("uuid", "-u", ""),
        ("uuid", "--tests", "choose"),
        ("sync", "-n", "10"),
    ] {
        check_contains(
            1,
            &format!("{command} {opt} {val}"),
            &format!("invalid option for '{command}': '{opt}'"),
        );
    }
}

#[test]
fn more_than_one_command() {
    for (command, bad) in [("uuid", "sync"), ("sync", "uuid")] {
        check_contains(
            1,
            &format!("{command} {bad}"),
            &format!("invalid argument for command '{command}': '{bad}'"),
        );
    }
    for cmd in [
        "uuid -n5 sync",
        "uuid -n5 sync -u",
        "sync -u uuid",
        "sync -u -o uuid -n5",
    ] {
        check_contains(1, cmd, "invalid argument for command");
    }
}

#[test]
fn readme_contains_usage_message() {
    let (output, _) = run("--help");
    let readme = std::fs::read_to_string(tests_dir().join("../README.md")).unwrap();
    assert!(readme.contains(&output[output.find("Usage").unwrap()..]));
}

#[test]
fn help() {
    check_contains(0, "help", USAGE_START);
    for help in [
        "-h",
        "--help",
        "-H",
        "--HELP",
        "--hElP",
        "--HeLp",
        "--H--e-L__p",
    ] {
        check_contains(0, help, USAGE_START);
    }
    // The help message is printed if `--help` is present, whatever else is given.
    for cmd in ["--help --update", "sync -uh", "-hu", "-ho", "sync -oh"] {
        check_contains(0, cmd, USAGE_START);
    }
}

#[test]
fn version() {
    let (output, code) = run("--version");
    assert_eq!(code, 0);
    let parts: Vec<&str> = output.trim().split('.').collect();
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()));
}

#[test]
fn uuid() {
    for cmd in [
        "uuid",
        "uuid -n 100",
        &format!("uuid -vq -n {}", "9".repeat(50)),
    ] {
        let (output, code) = run(cmd);
        assert_eq!(code, 0);
        for line in output.trim().lines() {
            assert_eq!(line.len(), 36);
            assert_eq!(line.as_bytes()[14], b'4');
        }
    }
    let (output, _) = run("uuid -n 100");
    let unique: std::collections::HashSet<&str> = output.lines().collect();
    assert_eq!(unique.len(), 100);
}

#[test]
fn config() {
    let expected = format!("{}\n", prob_specs_dir());
    check(0, "config --problem-specifications-directory", &expected);
    check_contains(
        1,
        "config",
        "Please choose an option. The available options for 'config' are:",
    );
    check_contains(1, "config", "\n      --problem-specifications-directory");
    check_contains(
        1,
        "config --offline",
        "invalid option for 'config': '--offline'",
    );
}

#[test]
fn completion() {
    for shell in ["bash", "fish", "zsh"] {
        let expected =
            std::fs::read_to_string(tests_dir().join(format!("../completions/configlet.{shell}")))
                .unwrap();
        let c = &shell[..1];
        for args in [
            format!("--shell {shell}"),
            format!("--shell {c}"),
            format!("-s {shell}"),
            format!("-s {c}"),
            format!("-s{c}"),
        ] {
            check(0, &format!("completion {args}"), &expected);
        }
    }
    check_contains(
        1,
        "completion -s powershell",
        "invalid value for '-s': 'powershell'",
    );
    check_contains(
        1,
        "completion",
        "Please choose a shell. For example: `configlet completion -s bash`",
    );
}

use std::{
    fs,
    io::{self, Seek, Write},
    os::unix::ffi::OsStringExt,
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

fn pype() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pype"))
}

fn spawn(command: &mut Command, input: &[u8]) -> Child {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start CLI test command");
    child.stdin.take().unwrap().write_all(input).unwrap();
    child
}

// Fixtures are small enough to fit in the pipes. Bound the wait so a FIFO regression
// fails the test instead of leaving the suite stuck.
fn wait(mut child: Child) -> io::Result<Output> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if child.try_wait()?.is_some() {
            return child.wait_with_output();
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    child.wait_with_output()?;
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "CLI test timed out",
    ))
}

fn run(command: &mut Command, input: &[u8]) -> Output {
    wait(spawn(command, input)).unwrap()
}

// For children that never read stdin. They may exit before a pipe write completes.
fn run_ignoring_stdin(command: &mut Command, input: &[u8]) -> Output {
    let mut stdin = tempfile::tempfile().unwrap();
    stdin.write_all(input).unwrap();
    stdin.rewind().unwrap();
    let child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start CLI test command");
    wait(child).unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

fn pipeline(args: &[&str], input: &[u8]) -> Output {
    let output = pipeline_into(Command::new("python3").arg("-I"), args, input);
    assert_success(&output);
    output
}

// The producer must finish by itself, whatever the consumer's exit status.
fn pipeline_into(consumer: &mut Command, args: &[&str], input: &[u8]) -> Output {
    let temp = tempfile::tempdir().unwrap();
    let mut pype = spawn(pype().args(args).env("TMPDIR", temp.path()), input);
    let python = consumer
        .stdin(Stdio::from(pype.stdout.take().unwrap()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let result = python.and_then(wait);
    if result.is_err() {
        let _ = pype.kill();
    }
    let producer = wait(pype).unwrap();
    let output = result.unwrap();
    assert_success(&producer);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    output
}

#[test]
fn no_code_copies_stdin_byte_for_byte() {
    let input = b"\0source\r\n\xff";
    let output = run(&mut pype(), input);
    assert_success(&output);
    assert_eq!(output.stdout, input);
}

#[test]
fn reports_usage_and_invalid_arguments_without_panicking() {
    let help = run(pype().arg("-h"), b"");
    assert_success(&help);
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("--input"));
    assert!(help.contains("--run"));

    let version = run(pype().arg("-v"), b"");
    assert_success(&version);
    assert!(version.stdout.starts_with(b"pype "));

    for args in [&["--run"][..], &["--input", "sample.txt"][..]] {
        let output = run(pype().args(args), b"");
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("require -e"));
        assert!(output.stdout.is_empty());
    }

    let invalid = std::ffi::OsString::from_vec(vec![0xff]);
    let output = run(pype().arg(invalid), b"");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Usage: pype"));
    assert!(!stderr.contains("panicked"));
}

#[test]
fn legacy_pipeline_chomps_only_line_endings() {
    let output = pipeline(
        &["-nle", "print('[' + line + ']')"],
        b"a \t\r\n\r\nfinal \t",
    );
    assert_eq!(output.stdout, b"[a \t]\n[]\n[final \t]\n");
}

#[test]
fn legacy_pipeline_honors_an_explicit_print_end() {
    let output = pipeline(&["-ne", "print(line); print('!', end='.')"], b"one\ntwo\n");
    assert_eq!(output.stdout, b"one\n!.two\n!.");
}

#[test]
fn python_line_endings_keep_all_statements_in_the_loop() {
    let code = "print(line)\rprint('!')\r\nprint('?')";
    let input = b"one\ntwo\n";
    let expected = b"one\n!\n?\ntwo\n!\n?\n";
    assert_eq!(pipeline(&["-nle", code], input).stdout, expected);

    let output = run(pype().args(["--run", "-nle", code]), input);
    assert_success(&output);
    assert_eq!(output.stdout, expected);
}

#[test]
fn multiline_strings_keep_their_contents() {
    let code = "# don't indent\nprint(repr(\"\"\"a\n  b\n\"\"\"), 'c\\\nd')\nprint(line if 'line' in globals() else '')";
    for (flags, input, expected) in [
        ("-le", &b""[..], &b"'a\\n  b\\n' cd\n\n"[..]),
        ("-nle", b"x\n", b"'a\\n  b\\n' cd\nx\n"),
    ] {
        assert_eq!(pipeline(&[flags, code], input).stdout, expected);

        let output = run(pype().args(["--run", flags, code]), input);
        assert_success(&output);
        assert_eq!(output.stdout, expected);
    }
}

#[test]
fn legacy_producer_stops_when_python_cannot_run_the_program() {
    for (args, error) in [
        (&["-e", "if :"][..], "SyntaxError"),
        (
            &["-m", "pype_missing_module", "-e", "pass"],
            "ModuleNotFoundError",
        ),
    ] {
        for input in [&b""[..], b"unread\n"] {
            let output = pipeline_into(Command::new("python3").arg("-I"), args, input);
            assert_eq!(output.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&output.stderr).contains(error));
        }
    }
}

#[test]
fn legacy_producer_waits_for_a_delayed_interpreter() {
    let output = pipeline_into(
        Command::new("sh").args(["-c", "cat | (sleep 0.3; exec python3 -I)"]),
        &["-e", "print(f.read())"],
        b"late",
    );
    assert_success(&output);
    assert_eq!(output.stdout, b"late");
}

#[test]
fn blank_and_comment_only_suites_are_valid() {
    for arg in ["", "# a comment\n"] {
        let output = pipeline(&["-ne", arg], b"a\n");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn input_option_emits_reusable_python_for_a_quoted_path() {
    let input_dir = tempfile::tempdir().unwrap();
    let name = "sample \"quoted\" \\ café\t\u{1b}\n.txt";
    fs::write(input_dir.path().join(name), b"alpha\nbeta\n").unwrap();

    let source = run_ignoring_stdin(
        pype()
            .current_dir(input_dir.path())
            .args(["--input", name, "-e", "print(f.read())"]),
        b"not the input",
    );
    assert_success(&source);
    let other_dir = tempfile::tempdir().unwrap();
    let output = run(
        Command::new("python3")
            .arg("-I")
            .current_dir(other_dir.path()),
        &source.stdout,
    );
    assert_success(&output);
    assert_eq!(output.stdout, b"alpha\nbeta\n");
}

#[test]
fn run_mode_reads_stdin_and_keeps_import_and_snippet_order() {
    let output = run(
        pype().args([
            "--run",
            "-m",
            "json",
            "-nl",
            "-e",
            "prefix = line.upper()",
            "-e",
            "print(json.dumps(prefix))",
        ]),
        b"hi \r\nbye\t",
    );
    assert_success(&output);
    assert_eq!(output.stdout, b"\"HI \"\n\"BYE\\t\"\n");
}

#[test]
fn run_mode_supports_file_input_and_preserves_python_exit_status() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("sample.txt"), b"file input").unwrap();
    let output = run_ignoring_stdin(
        pype().current_dir(temp.path()).args([
            "--run",
            "--input",
            "sample.txt",
            "-e",
            "print(f.read()); raise SystemExit(7)",
        ]),
        b"stdin input",
    );
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(output.stdout, b"file input");
}

#[test]
fn run_mode_reports_a_missing_interpreter() {
    let temp = tempfile::tempdir().unwrap();
    let output = run(
        pype()
            .args(["--run", "-e", "print(1)"])
            .env("PATH", temp.path()),
        b"",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("could not start python3"));
}

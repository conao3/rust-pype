use std::{
    fs,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::Path,
    process,
};

use pype::{gen_python, generator, types};

const USAGE: &str = "Usage: pype [options]";

fn options() -> getopts::Options {
    let mut opts = getopts::Options::new();

    opts.optflag("h", "help", "print this help menu");
    opts.optflag("v", "version", "print the version");
    opts.optmulti("e", "", "add Python code (repeatable)", "command");
    opts.optflag("n", "", "iterate over input lines");
    opts.optflag(
        "l",
        "",
        "use normal print behavior and, with -n, chomp lines",
    );
    opts.optmulti("m", "module", "import module", "module");
    opts.optopt(
        "",
        "input",
        "read a file instead of stdin (requires -e)",
        "path",
    );
    opts.optflag("", "run", "run directly with python3 (requires -e)");

    opts
}

enum Input<'a> {
    Path(&'a str),
    Stdin,
    /// A Python variable that already holds the open input.
    Opened(&'a str),
}

fn generate(opts: &getopts::Options, args: &getopts::Matches, input: Input<'_>) -> String {
    let mut arena = types::LispArena::default();
    let e = gen_python::do_e(opts, args, &mut arena);
    let e = gen_python::do_l(e, opts, args, &mut arena);
    let e = gen_python::do_n(e, opts, args, &mut arena);
    let e = gen_python::do_l_post(e, opts, args, &mut arena);
    let e = match input {
        Input::Path(path) => gen_python::do_inpt(e, path, opts, args, &mut arena),
        Input::Stdin => gen_python::do_stdin(e, &mut arena),
        Input::Opened(name) => {
            let with = arena.alloc_symbol("with");
            let name = arena.alloc_symbol(name);
            let f = arena.alloc_symbol("f");
            pype::alloc!(arena, [with, name, f, e])
        }
    };
    let e = gen_python::do_m(e, opts, args, &mut arena);
    generator::gen(&e)
}

fn python_string(s: &str) -> String {
    let mut arena = types::LispArena::default();
    generator::gen(&arena.alloc(s.into()))
}

fn path_text(path: &Path) -> io::Result<&str> {
    path.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the absolute input path is not valid UTF-8",
        )
    })
}

fn emit(source: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{source}")?;
    stdout.flush()
}

fn exec_python(source: &str) -> io::Result<()> {
    // Replace pype so Python receives the original stdin and exit status and signals are preserved.
    let err = process::Command::new("python3")
        .arg("-c")
        .arg(source)
        .exec();
    Err(io::Error::new(
        err.kind(),
        format!("could not start python3: {err}"),
    ))
}

fn stream_stdin(opts: &getopts::Options, args: &getopts::Matches) -> io::Result<()> {
    let tmp_dir = tempfile::tempdir()?;
    let fifo_path = std::path::absolute(tmp_dir.path())?.join("input.fifo");
    nix::unistd::mkfifo(
        &fifo_path,
        nix::sys::stat::Mode::S_IRUSR | nix::sys::stat::Mode::S_IWUSR,
    )?;
    // Open the FIFO before compiling the program. If a syntax error or a failed import then stops
    // Python, the write below ends with a broken pipe instead of waiting for a reader forever.
    let program = generate(opts, args, Input::Opened("_pype_input"));
    emit(&format!(
        "with open({}) as _pype_input:\n    exec(compile({}, \"<stdin>\", \"exec\"))",
        python_string(path_text(&fifo_path)?),
        python_string(&program),
    ))?;

    // The downstream Python interpreter needs EOF on its source before it can open the FIFO.
    nix::unistd::close(1)?;
    let mut fifo = fs::OpenOptions::new().write(true).open(&fifo_path)?;
    io::copy(&mut io::stdin().lock(), &mut fifo)?;
    Ok(())
}

fn run(opts: &getopts::Options, args: &getopts::Matches) -> io::Result<()> {
    let direct = args.opt_present("run");
    let input = args.opt_str("input");

    if !args.opt_present("e") {
        if direct || input.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--input and --run require -e",
            ));
        }
        // With no -e, forward Python source (or any other bytes) unchanged.
        let mut stdout = io::stdout().lock();
        io::copy(&mut io::stdin().lock(), &mut stdout)?;
        return stdout.flush();
    }

    if let Some(input) = input {
        let path = std::path::absolute(input)?;
        let source = generate(opts, args, Input::Path(path_text(&path)?));
        if direct {
            exec_python(&source)
        } else {
            emit(&source)
        }
    } else if direct {
        exec_python(&generate(opts, args, Input::Stdin))
    } else {
        stream_stdin(opts, args)
    }
}

fn main() {
    let opts = options();
    let args = match opts.parse(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("{err}");
            eprint!("{}", opts.usage(USAGE));
            process::exit(1);
        }
    };

    let result = if args.opt_present("help") {
        emit(opts.usage(USAGE).trim_end())
    } else if args.opt_present("version") {
        emit(&format!(
            "pype {}\n{}",
            env!("CARGO_PKG_VERSION"),
            opts.usage(USAGE).trim_end()
        ))
    } else {
        run(&opts, &args)
    };

    if let Err(err) = result {
        if err.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("pype: {err}");
            process::exit(1);
        }
    }
}

use crate::types;

pub fn do_inpt(
    cur: types::LispExpRef,
    path: &str,
    _opts: &getopts::Options,
    _args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    let s_with = arena.alloc(types::LispAtom::new_symbol("with").into());
    let s_call = arena.alloc(types::LispAtom::new_symbol("call").into());
    let s_open = arena.alloc(types::LispAtom::new_symbol("open").into());
    let s_f = arena.alloc(types::LispAtom::new_symbol("f").into());
    let path = arena.alloc(path.into());

    crate::alloc!(arena, [s_with, [s_call, s_open, path], s_f, cur])
}

/// Bind the process's stdin to f with the same newline handling as a file.
pub fn do_stdin(cur: types::LispExpRef, arena: &mut types::LispArena) -> types::LispExpRef {
    let open = arena.alloc(types::LispAtom::new_raw_text("open(0, closefd=False)").into());
    let with = arena.alloc_symbol("with");
    let f = arena.alloc_symbol("f");
    crate::alloc!(arena, [with, open, f, cur])
}

pub fn do_e(
    _opts: &getopts::Options,
    args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    let commands = args.opt_strs("e");
    let s_progn = arena.alloc(types::LispAtom::new_symbol("progn").into());

    let mut cur = crate::alloc!(arena, []);
    for cmd in commands.iter().rev() {
        // Python recognizes CR, CRLF and LF as physical line endings before indentation.
        let cmd = cmd.replace("\r\n", "\n").replace('\r', "\n");
        let v = arena.alloc(types::LispAtom::new_raw_text(cmd).into());
        cur = crate::alloc!(arena, [v; cur]);
    }
    crate::alloc!(arena, [s_progn; cur])
}

pub fn do_n(
    cur: types::LispExpRef,
    _opts: &getopts::Options,
    args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    match args.opt_present("n") {
        true => {
            let s_for = arena.alloc(types::LispAtom::new_symbol("for").into());
            let s_line = arena.alloc(types::LispAtom::new_symbol("line").into());
            let s_f = arena.alloc(types::LispAtom::new_symbol("f").into());
            crate::alloc!(arena, [s_for, s_line, s_f, cur])
        }
        false => cur,
    }
}

pub fn do_l(
    cur: types::LispExpRef,
    _opts: &getopts::Options,
    args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    if args.opt_present("l") && args.opt_present("n") {
        let s_progn = arena.alloc(types::LispAtom::new_symbol("progn").into());
        let s_assign = arena.alloc(types::LispAtom::new_symbol("assign").into());
        let s_line = arena.alloc(types::LispAtom::new_symbol("line").into());
        let s_call = arena.alloc(types::LispAtom::new_symbol("call").into());
        let s_attr = arena.alloc(types::LispAtom::new_symbol("attr").into());
        let s_rstrip = arena.alloc(types::LispAtom::new_symbol("rstrip").into());
        let newline = arena.alloc("\n".into());
        crate::alloc!(
            arena,
            [
                s_progn,
                [
                    s_assign,
                    s_line,
                    [s_call, [s_attr, s_line, s_rstrip], newline]
                ],
                cur
            ]
        )
    } else {
        cur
    }
}

pub fn do_l_post(
    cur: types::LispExpRef,
    _opts: &getopts::Options,
    args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    if args.opt_present("l") {
        return cur;
    }

    let setup = arena.alloc(
        types::LispAtom::new_raw_text(
            r#"import builtins
def print(*args, **kwargs):
    kwargs.setdefault("end", "")
    return builtins.print(*args, **kwargs)"#,
        )
        .into(),
    );
    let progn = arena.alloc_symbol("progn");
    crate::alloc!(arena, [progn, setup, cur])
}

pub fn do_m(
    cur: types::LispExpRef,
    _opts: &getopts::Options,
    args: &getopts::Matches,
    arena: &mut types::LispArena,
) -> types::LispExpRef {
    let modules = args.opt_strs("m");
    if modules.is_empty() {
        return cur;
    }

    let s_progn = arena.alloc(types::LispAtom::new_symbol("progn").into());
    let s_import = arena.alloc(types::LispAtom::new_symbol("import").into());

    let mut cur = crate::alloc!(arena, [cur]);
    for module in modules.iter().rev() {
        let v = arena.alloc(types::LispAtom::new_raw_text(module).into());
        cur = crate::alloc!(arena, [[s_import, v]; cur]);
    }
    crate::alloc!(arena, [s_progn; cur])
}

use crate::types;

#[derive(Clone, Copy)]
enum Lex {
    Str {
        quote: char,
        width: usize,
        formatted: bool,
    },
    // A replacement field in a formatted string, with its bracket depth.
    Field(usize),
    FormatSpec,
}

/// For each physical line, report whether it starts inside a Python string literal.
fn lines_starting_in_string(source: &str) -> Vec<bool> {
    let chars = source.chars().collect::<Vec<_>>();
    let mut stack: Vec<Lex> = Vec::new();
    let mut lines = vec![false];
    let mut pos = 0;

    while pos < chars.len() {
        let ch = chars[pos];
        let following = chars.get(pos + 1).copied();
        let mut next = pos + 1;

        match stack.last().copied() {
            Some(Lex::Str {
                quote,
                width,
                formatted,
            }) => {
                if ch == '\\' {
                    // A backslash hides the next character, except a brace in a formatted string.
                    if !(formatted && matches!(following, Some('{' | '}'))) {
                        next += 1;
                    }
                } else if chars[pos..].starts_with(&[quote; 3][..width]) {
                    stack.pop();
                    next = pos + width;
                } else if ch == '\n' && width == 1 {
                    // Unterminated string. Python will report it.
                    stack.pop();
                } else if formatted && ch == '{' {
                    if following == Some('{') {
                        next += 1;
                    } else {
                        stack.push(Lex::Field(0));
                    }
                }
            }
            Some(Lex::FormatSpec) => match ch {
                '{' => stack.push(Lex::Field(0)),
                '}' => stack.truncate(stack.len() - 2),
                _ => {}
            },
            code => match (ch, code) {
                ('#', _) => {
                    while chars.get(next).is_some_and(|&ch| ch != '\n') {
                        next += 1;
                    }
                }
                ('"' | '\'', _) => {
                    let width = if chars[pos..].starts_with(&[ch; 3]) {
                        3
                    } else {
                        1
                    };
                    let prefix = chars[..pos]
                        .iter()
                        .rev()
                        .take_while(|ch| ch.is_alphanumeric() || **ch == '_')
                        .map(char::to_ascii_lowercase)
                        .collect::<String>();
                    // The prefix is collected backwards, but either letter order is valid.
                    let formatted = matches!(&*prefix, "f" | "fr" | "rf" | "t" | "tr" | "rt");
                    stack.push(Lex::Str {
                        quote: ch,
                        width,
                        formatted,
                    });
                    next = pos + width;
                }
                ('}', Some(Lex::Field(0))) => {
                    stack.pop();
                }
                (':', Some(Lex::Field(0))) => stack.push(Lex::FormatSpec),
                ('(' | '[' | '{', Some(Lex::Field(depth))) => {
                    stack.pop();
                    stack.push(Lex::Field(depth + 1));
                }
                (')' | ']' | '}', Some(Lex::Field(depth))) => {
                    stack.pop();
                    stack.push(Lex::Field(depth.saturating_sub(1)));
                }
                _ => {}
            },
        }

        next = next.min(chars.len());
        for _ in chars[pos..next].iter().filter(|&&ch| ch == '\n') {
            lines.push(!stack.is_empty());
        }
        pos = next;
    }
    lines
}

fn indent(s: &str) -> String {
    // Indenting a line that continues a string literal would change the string's value.
    let mut body = s
        .lines()
        .zip(lines_starting_in_string(s))
        .map(|(line, in_string)| {
            if in_string {
                line.to_string()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Python requires a statement even when a suite consists only of comments or blank lines.
    if s.lines().all(|line| {
        let line = line.trim_start_matches([' ', '\t', '\x0c', '\r']);
        line.is_empty() || line.starts_with('#')
    }) {
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str("    pass");
    }
    body
}

fn gen_string(s: &str) -> String {
    use std::fmt::Write as _;

    let mut escaped = String::with_capacity(s.len() + 2);
    escaped.push('"');
    for ch in s.chars() {
        match ch {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            ch if ch.is_control() => {
                write!(&mut escaped, "\\x{:02x}", u32::from(ch))
                    .expect("writing to a String cannot fail");
            }
            ch => escaped.push(ch),
        }
    }
    escaped.push('"');
    escaped
}

fn gen_atom(atom: &types::LispAtom) -> String {
    match atom {
        types::LispAtom::Symbol(s) => match &**s {
            "t" => "True".to_string(),
            "nil" => "None".to_string(),
            "true" => "True".to_string(),
            "false" => "False".to_string(),
            _ => s.to_string(),
        },
        types::LispAtom::String(s) => gen_string(s),
        _ => atom.to_string(),
    }
}

fn gen_cons(car: &types::LispExpRef, cdr: &types::LispExpRef) -> String {
    let car_ptr = car.upgrade().unwrap();
    let fn_ = match &*car_ptr.borrow() {
        types::LispExp::Atom(types::LispAtom::Symbol(s)) => s.clone(),
        _ => panic!("WrongTypeArgument: atom; car"),
    };

    match &*fn_ {
        "kw" => gen_cons_kw(cdr),
        "call" => gen_cons_call(cdr),
        "for" => gen_cons_for(cdr),
        "with" => gen_cons_with(cdr),
        "progn" => gen_cons_progn(cdr),
        "attr" => gen_cons_attr(cdr),
        "assign" => gen_cons_assign(cdr),
        "import" => gen_cons_import(cdr),
        "lambda" => gen_cons_lambda(cdr),
        "*" => gen_cons_star(cdr),
        "**" => gen_cons_dstar(cdr),
        _ => panic!("Unknown function: {}", fn_),
    }
}

fn gen_cons_kw(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();

    format!("{}={}", gen(&v1), gen(&v2))
}

fn gen_cons_call(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let fn_ = arg_iter.next().unwrap();
    let fn_args_str = arg_iter.map(|x| gen(&x)).collect::<Vec<_>>().join(", ");

    format!("{}({})", gen(&fn_), fn_args_str)
}

fn gen_cons_for(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();
    let v3 = arg_iter.next().unwrap();

    format!("for {} in {}:\n{}", gen(&v1), gen(&v2), indent(&gen(&v3)))
}

fn gen_cons_with(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();
    let v3 = arg_iter.next().unwrap();

    format!("with {} as {}:\n{}", gen(&v1), gen(&v2), indent(&gen(&v3)))
}

fn gen_cons_progn(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let arg_iter = args_ptr.borrow().iter();
    arg_iter.map(|x| gen(&x)).collect::<Vec<_>>().join("\n")
}

fn gen_cons_attr(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();

    format!("{}.{}", gen(&v1), gen(&v2))
}

fn gen_cons_assign(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();

    format!("{} = {}", gen(&v1), gen(&v2))
}

fn gen_cons_import(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();

    format!("import {}", gen(&v1))
}

fn gen_cons_lambda(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();
    let v2 = arg_iter.next().unwrap();

    let largs = match &*v1.upgrade().unwrap().borrow() {
        types::LispExp::Atom(..) => gen(&v1),
        types::LispExp::Cons { .. } => {
            let v1_iter = v1.upgrade().unwrap().borrow().iter();
            v1_iter.map(|x| gen(&x)).collect::<Vec<_>>().join(", ")
        }
    };

    format!("lambda {}: {}", largs, gen(&v2))
}

fn gen_cons_star(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();

    format!("*{}", gen(&v1))
}

fn gen_cons_dstar(args: &types::LispExpRef) -> String {
    let args_ptr = args.upgrade().unwrap();

    let mut arg_iter = args_ptr.borrow().iter();
    let v1 = arg_iter.next().unwrap();

    format!("**{}", gen(&v1))
}

pub fn gen(exp: &types::LispExpRef) -> String {
    let exp_ptr = exp.upgrade().unwrap();
    let x = match &*exp_ptr.borrow() {
        types::LispExp::Atom(atom) => gen_atom(atom),
        types::LispExp::Cons { car, cdr } => gen_cons(car, cdr),
    };
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gen_atom() {
        assert_eq!(
            gen_atom(&types::LispAtom::new_symbol("t")),
            "True".to_string()
        );
        assert_eq!(
            gen_atom(&types::LispAtom::new_symbol("nil")),
            "None".to_string()
        );
        assert_eq!(
            gen_atom(&types::LispAtom::new_symbol("true")),
            "True".to_string()
        );
        assert_eq!(
            gen_atom(&types::LispAtom::new_symbol("false")),
            "False".to_string()
        );
        assert_eq!(
            gen_atom(&types::LispAtom::new_symbol("foo")),
            "foo".to_string()
        );
        assert_eq!(gen_atom(&types::LispAtom::Int(1)), "1".to_string());
        assert_eq!(gen_atom(&types::LispAtom::Float(1.1)), "1.1".to_string());
        assert_eq!(
            gen_atom(&types::LispAtom::String("foo".to_string())),
            "\"foo\"".to_string()
        );
    }

    #[test]
    fn test_indent_keeps_string_contents() {
        for (source, expected) in [
            ("x = \"\"\"a\nb\"\"\"\ny", "    x = \"\"\"a\nb\"\"\"\n    y"),
            ("x = 'a\\\nb'\ny", "    x = 'a\\\nb'\n    y"),
            ("r'''\\'''\na'''\ny", "    r'''\\'''\na'''\n    y"),
            ("# don't \"\"\"\ny", "    # don't \"\"\"\n    y"),
            ("(1,\n2)\ny", "    (1,\n    2)\n    y"),
            ("'' ''\ny", "    '' ''\n    y"),
            ("'open\ny", "    'open\n    y"),
            // Quotes in a replacement field do not close the enclosing string.
            (
                "f'''{d['''k''']}\na'''\ny",
                "    f'''{d['''k''']}\na'''\n    y",
            ),
            ("f'''{{'''\ny", "    f'''{{'''\n    y"),
            ("rf'''\\{x:{w}}\na'''\ny", "    rf'''\\{x:{w}}\na'''\n    y"),
            ("f'{ {1: 2}[1]:>3}'\ny", "    f'{ {1: 2}[1]:>3}'\n    y"),
        ] {
            assert_eq!(indent(source), expected);
        }
    }

    #[test]
    fn test_gen_cons_kw() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("kw").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("end").into());
        let c3 = arena.alloc("".into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        assert_eq!(gen(&e1), "end=\"\"".to_string());
    }

    #[test]
    fn test_gen_cons_call() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("kw").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("end").into());
        let c3 = arena.alloc("".into());
        let c4 = arena.alloc(types::LispAtom::new_symbol("call").into());
        let c5 = arena.alloc(types::LispAtom::new_symbol("print").into());
        let c6 = arena.alloc(types::LispAtom::new_symbol("line").into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        let e2 = crate::alloc!(arena, [c4, c5, c6, e1]);

        assert_eq!(gen(&e2), "print(line, end=\"\")".to_string());
    }

    #[test]
    fn test_gen_cons_for() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("kw").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("end").into());
        let c3 = arena.alloc("".into());
        let c4 = arena.alloc(types::LispAtom::new_symbol("call").into());
        let c5 = arena.alloc(types::LispAtom::new_symbol("print").into());
        let c6 = arena.alloc(types::LispAtom::new_symbol("line").into());
        let c7 = arena.alloc(types::LispAtom::new_symbol("for").into());
        let c8 = arena.alloc(types::LispAtom::new_symbol("line").into());
        let c9 = arena.alloc(types::LispAtom::new_symbol("f").into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        let e2 = crate::alloc!(arena, [c4, c5, c6, e1]);
        let e3 = crate::alloc!(arena, [c7, c8, c9, e2]);

        let expect = "\
for line in f:
    print(line, end=\"\")";
        assert_eq!(gen(&e3), expect.to_string());
    }

    #[test]
    fn test_gen_cons_with() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("kw").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("end").into());
        let c3 = arena.alloc("".into());
        let c4 = arena.alloc(types::LispAtom::new_symbol("call").into());
        let c5 = arena.alloc(types::LispAtom::new_symbol("print").into());
        let c6 = arena.alloc(types::LispAtom::new_symbol("line").into());
        let c7 = arena.alloc(types::LispAtom::new_symbol("for").into());
        let c8 = arena.alloc(types::LispAtom::new_symbol("line").into());
        let c9 = arena.alloc(types::LispAtom::new_symbol("f").into());
        let c10 = arena.alloc(types::LispAtom::new_symbol("with").into());
        let c11 = arena.alloc(types::LispAtom::new_symbol("open").into());
        let c12 = arena.alloc("./temp".into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        let e2 = crate::alloc!(arena, [c4, c5, c6, e1]);
        let e3 = crate::alloc!(arena, [c7, c8, c9, e2]);
        let e4 = crate::alloc!(arena, [c10, [c4, c11, c12], c9, e3]);

        let expect = "\
with open(\"./temp\") as f:
    for line in f:
        print(line, end=\"\")";
        assert_eq!(gen(&e4), expect.to_string());
    }

    #[test]
    fn test_gen_progn() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("progn").into());

        let args = ["print(\"hello\")", "print(\"world\")"];
        let mut cur = crate::alloc!(arena, []);
        for arg in args.iter().rev() {
            let c2 = arena.alloc(types::LispAtom::new_raw_text(*arg).into());
            cur = crate::alloc!(arena, [c2; cur]);
        }

        let e1 = crate::alloc!(arena, [c1; cur]);
        let expect = "\
print(\"hello\")
print(\"world\")";
        assert_eq!(gen(&e1), expect.to_string());
    }

    #[test]
    fn test_gen_attr() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("attr").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("foo").into());
        let c3 = arena.alloc(types::LispAtom::new_symbol("bar").into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        assert_eq!(gen(&e1), "foo.bar".to_string());
    }

    #[test]
    fn test_gen_attr_call() {
        let mut arena = types::LispArena::default();
        let c1 = arena.alloc(types::LispAtom::new_symbol("attr").into());
        let c2 = arena.alloc(types::LispAtom::new_symbol("foo").into());
        let c3 = arena.alloc(types::LispAtom::new_symbol("bar").into());
        let c4 = arena.alloc(types::LispAtom::new_symbol("call").into());

        let e1 = crate::alloc!(arena, [c1, c2, c3]);
        let e2 = crate::alloc!(arena, [c4, e1]);

        assert_eq!(gen(&e2), "foo.bar()".to_string());
    }
}

# Stage 1 source and test audit

All seven source and three integration test files at 5af44656262ea0b071341505fed69a530cf6c906 are in scope. See audit.json for the inventory. Findings require independent verification before edits.

Nine of ten native runs pass. The median successful warm run takes 0.508704 s. See baseline.json for individual results.

## F01 Child stdin race

`tests/cli_test.rs:14-22,148-159` (bug)

Run 5 fails at write_all with BrokenPipe. The quoted-path test writes unrelated stdin to a producer that only emits source and can exit first. Use a file-backed stdin fixture for ignored input so the distinction remains testable without a pipe race.

## F02 Broken exported macro arm

`src/types/lisp_exp.rs:191-211` (bug)

A downstream Rust 2021 caller with fn main() -> Result<(), ()> { let a = vec![Ok::<_, ()>(1)]; pype::extract_args!(a, env, (x), { Ok(()) }) } fails with E0433 for both types::nil! and types::extract_args!. The latter macro is exported at crate root. The wildcard arm and the inherent method are separate paths. Preserve the public API during review.

## F03 Indentation changes string data

`src/generator.rs:3-8` (bug)

Pass --run -le a snippet containing print(repr("""a followed by a physical newline and b""")). Python prints 'a\nb'. The generated suite prints 'a\n    b' because indent prefixes every physical line, including literal contents. Verify both with and without -n.

## F04 FIFO writer can wait indefinitely

`src/main.rs:83-96 and src/gen_python.rs:116-136` (bug)

In the legacy pipeline, a failing -m import executes before Python opens the FIFO. Python exits while the producer blocks in open for writing. Syntax errors have the same effect. The README documents the wait and the test helper kills the producer on interpreter failure. Verify with a bounded pipeline and preserve the normal reader handshake.

## F05 Repeated call assertion

`tests/lisp_notation_test.rs:3-43` (duplication)

Both tests build the same six atoms and check the same printed call. The second also checks the enclosing loop. Verify the standalone case adds no isolation coverage before consolidating.

## F06 Repeated singleton assertion

`src/types/lisp_arena.rs:82-111` (duplication)

Both macro tests check the same singleton list. The dotted-list test also needs the singleton as a tail. Keep its fixture and distinct tail assertions.

## F07 Repeated nested fixtures

`src/generator.rs:241-320` (duplication)

The kw, call, for and with tests repeat the inner print expression setup. Each asserts a distinct rendering. Share only the construction if separate failure localization survives.

## F08 Repeated argument unpacking

`src/generator.rs:83-195` (duplication)

The fixed-arity handlers repeatedly upgrade, borrow, iterate and unwrap one to three operands. Check missing and surplus arguments before sharing logic. LispExp::extract_args enforces an upper bound that these handlers currently omit.

## F09 Section labels echo declarations

`src/types/lisp_exp.rs:97,118,213,289` (comment)

Constructors, Accessors, Iter and Setters label adjacent declarations without explaining weak reference lifetimes or panic conditions. Preserve the three executable examples.

## Other checks

- No unconditional passes or tautological tests found. The 27 tests include three doctests. Duplicate assertions can still fail.
- No redundant forwarding wrapper or confirmed dead legacy path. The CLI command helper centralizes binary lookup. The legacy FIFO mode remains documented. Unused public items require compatibility review.
- The 10 ms sleep at tests/cli_test.rs:33 polls child completion against a 10 s deadline. No unconditional slow delay or victim sleep finding.

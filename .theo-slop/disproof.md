# Stage 2 independent review

Reviewed `637bdf6fec0e8bfa842e5de888978718407283da`. Four findings survived, four were disproved as actionable changes and one was vetoed for compatibility.

## F01 Ignored stdin can break the test writer (survived)

The helper unwraps write_all before waiting. Neither the quoted-path emitter nor the file-based --run snippet needs stdin. Forcing a valid schedule by waiting before writing produced EPIPE after exits 0 and 7 respectively. This explains baseline run 5 despite a green rerun. Use prefilled, rewound stdin files for these ignored inputs. Keep real pipe failures visible for consumers.

## F02 Exported macro fails for named bindings (survived)

Rust 2021 external calls to pype::extract_args! with (x) and (&optional x) on vec![Ok::<_, ()>(1)] in a Result<(), ()> main both failed with E0433. No types::nil! exists and extract_args! is exported at crate root. The wildcard control compiled and ran. Preserve all arms and the separate inherent method. Check binding types too, since collecting Result already removes one error layer before the required arm applies ?.

## F03 Suite indentation changes literal contents (survived)

With a physical newline between a and b in print(repr("""a\nb""")), python3 -c reported zero spaces before b. With one input line, --run -le inserted four and --run -nle inserted eight. Each with or for wrapper indents every physical line of RawText. Preserve literal bytes, real suite indentation, newline normalization and the blank-suite pass fallback.

## F04 Legacy producer outlives a failed interpreter (survived)

With empty stdin, piping to python3 -I succeeded for -e print(f.read()). A missing -m module and invalid syntax (if :) each exited Python with status 1 before open. Both producers remained blocked after one second and exited 0 when a late FIFO reader opened. The blocking writer has no other completion path without a reader or interruption. README.md:127 documents the wait and tests/cli_test.rs kills failed producers. Preserve valid delayed readers. A fixed timeout cannot distinguish delay from failure.

## F05 Standalone call rendering (disproved)

The first test formats the call before any loop exists. test_stmt1 formats it after cloning its weak handle into the loop. A failure constructing the loop could mask the inner check. The expected text repeats, but removing the isolated test has no measured benefit.

## F06 Singleton list assertion (disproved)

Both tests really do check (1). The second uses e1 as the explicit tail of e3, so its construction must stay. Checking the tail first distinguishes fixture failures from splicing failures. Dropping one assertion is low-signal churn.

## F07 Nested generator fixtures (disproved)

The kw test builds only a keyword. The others assert a call, a loop and a context manager at different nesting depths. The with case reuses call and f symbols. Sharing these weak handles requires keeping their arena alive. Local construction is clear and no defect or timing win was shown.

## F08 Argument unpacking (vetoed)

Public generator::gen accepts hand-built trees. Fixed handlers unwrap missing operands but stop after the required prefix. LispExp::extract_args collects the entire list, upgrades references and rejects surplus operands at a fixed upper bound. Substitution would change downstream behavior. A new prefix helper would be speculative. An external probe rendered (kw x y x) as x=y and caught the panic for (kw x).

## F09 Section headings (disproved)

Constructors, Accessors and Setters document separate public impl blocks. Iter marks the iterator definitions. These headings are accurate navigation aids. Removing them is cosmetic. Retain all three doctests.

## Verification and safeguards

- cargo test --locked passed including three doctests on Rust 1.100.1 with Python 3.12.14. Separate probes exercised failure paths.
- Keep every symbol in api-surface.before.txt, including crate-root macros, types reexports, iterator and conversion implementations, and CLI modes. No dead public path established.
- The sole sleep polls every 10 ms against a 10 s deadline. No victim sleep was identified. Preserve both timings.
- Recomputed ten paired log ratios from 10wh.md. Geometric mean 1.271642x and lower 95% endpoint 1.162068x fall below 1.5x. Reject the print substitution.
- ci-wins.md compares local target reuse without hosted transfer costs. No verified net CI gain. Workflow tags match actions.lock. Leave both files unchanged.

WORKFLOW_ACTIONS_LOCK_NEEDED: no

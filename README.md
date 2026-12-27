<p align="center"><img src="docs/assets/banner.png" alt="pype: Write quick Python scripts for text processing from the command line" width="880"></p>
<p align="center"><strong>Write quick Python scripts for text processing from the command line</strong></p>
<p align="center"><a href="https://crates.io/crates/pype"><img src="https://img.shields.io/crates/v/pype" alt="crates.io"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-pype" alt="License"></a> <a href="https://github.com/conao3/rust-pype/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-pype?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick start</a> | <a href="#before-and-after">Before and after</a> | <a href="#options">Options</a> | <a href="#license">License</a></p>
<h1>pype</h1>

Writing quick line-oriented text filters with `python3 -c` gets verbose because Python requires explicit `sys.stdin` loops, imports, and newline handling on one line. `pype` brings Perl-style flags (`-n`, `-l`, `-e`, `-m`) to Python, generating readable Python source or executing it directly with `python3` via a FIFO so syntax and import errors fail cleanly without hanging upstream pipes.

## Quick start

Install `pype` (`v0.2.1`) from crates.io (`python3` is required at runtime):

```bash
cargo install pype

# Run directly on stdin
pype -nle 'print("- " + line)' --run < sample.txt

# Or inspect the generated Python script before running it
pype -nle 'print("- " + line)'
```

## Before and after

Before (raw `python3 -c`):

```bash
python3 -c 'import sys
for line in sys.stdin:
    line = line.rstrip("\r\n")
    print("- " + line)' < sample.txt
```

After (`pype`):

```bash
pype -nle 'print("- " + line)' --run < sample.txt
```

Omitting `--run` prints the generated Python code to stdout so you can pipe it to `python3` or save it as a standalone script:

```bash
pype -m json -nle 'print(json.loads(line)["id"])' --input events.jsonl | python3
```

## Options

| Flag | Effect |
| --- | --- |
| `-e <code>` | Python expression or statements to execute |
| `-n` | Loop over input lines and bind each line to `line` |
| `-l` | Strip trailing newline characters from `line` |
| `-m <mod>` | Import module `<mod>` before running user code |
| `--input <path>` | Embed a file path as the input source |
| `--run` | Execute the generated script directly via `exec python3 -c` using a FIFO |

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
Copyright (c) conao3.

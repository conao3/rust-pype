<p align="center"><img src="docs/assets/banner.png" alt="pype: Write quick Python scripts for text processing from the command line" width="880"></p>

<p align="center"><strong>Write quick Python scripts for text processing from the command line</strong></p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-pype" alt="License"></a> <a href="https://github.com/conao3/rust-pype/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-pype?style=flat" alt="GitHub stars"></a></p>

<p align="center"><a href="#installation">Installation</a> | <a href="#usage">Usage</a> | <a href="#license">License</a></p>

<h1>pype</h1>

A Python one-liner helper written in Rust. Inspired by Perl's command-line options, pype makes it easy to write quick Python scripts for text processing directly from the command line.

## Installation

```bash
cargo install pype
```

## Overview

With `-e`, pype generates Python source. Pipe that source to Python, or use `--run` to execute it directly with `python3` from your PATH. Your code can read standard input from the file object `f`. With no `-e`, pype passes standard input through unchanged.

## Usage

### Basic Example

Create a sample file for the examples below:

```bash
cat > sample.txt << 'EOF'
1
2
3
EOF
```

### Execute Python Code (`-e`)

Run arbitrary Python code with access to stdin via the `f` variable:

```bash
cat sample.txt | pype -e 'print(f.read())' | python
# Output:
# 1
# 2
# 3
```

```bash
cat sample.txt | pype -e 'print(f.read().splitlines())' | python
# Output: ['1', '2', '3']
```

### Line-by-Line Processing (`-n`)

Process each line individually. The current line is available as the `line` variable:

```bash
cat sample.txt | pype -ne 'print("- " + line)' | python
# Output:
# - 1
# - 2
# - 3
```

### Auto-Chomp Mode (`-l`)

With `-n`, `-l` removes the line ending while preserving trailing spaces and tabs. It also restores Python's usual `print()` behavior:

```bash
cat sample.txt | pype -nle 'print("- " + line + " [end]")' | python
# Output:
# - 1 [end]
# - 2 [end]
# - 3 [end]
```

Without `-l`, each input line keeps its newline and pype's `print()` defaults to `end=""` so it does not add another one. An explicit `end=` still takes precedence:

```bash
cat sample.txt | pype -ne 'print("- " + line + " [end]")' | python
# Output:
# - 1
#  [end]- 2
#  [end]- 3
#  [end]
```

### Import Modules (`-m`)

Import Python modules for use in your code:

```bash
cat sample.txt | pype -m datetime -nle 'print(f"Day {line}: {datetime.date(2023, 3, 8) + datetime.timedelta(days=int(line))}")' | python
# Output:
# Day 1: 2023-03-09
# Day 2: 2023-03-10
# Day 3: 2023-03-11
```

Works with any installed Python package. For example, if you have BeautifulSoup installed and an HTML file named `page.html`:

```bash
pype -m bs4 -le 'soup = bs4.BeautifulSoup(f.read(), "html.parser"); [print(h.get_text(strip=True)) for h in soup.find_all("h2")]' < page.html | python3
```

### Run directly (`--run`)

Use `--run` with `-e` to execute the snippet without a separate `| python3` stage. Input still comes from stdin unless you supply `--input`. The command exits with Python's exit status.

```bash
pype --run -nle 'print(int(line) * 2)' < sample.txt
# Output: 2, 4, and 6 on separate lines
```

### Use a file as input (`--input`)

With `--input PATH`, the generated script reads from the file instead of stdin. Without `--run`, pype only writes the source; you can save it and run it later, even from another directory. Relative paths are resolved when you invoke pype, but the file is opened when Python runs.

```bash
pype --input sample.txt -nle 'print(int(line) * 2)' > double.py
python3 double.py

pype --run --input sample.txt -nle 'print(int(line) * 2)'
```

Without either option, pipe pype into a Python interpreter as shown above. In that mode the producer waits for Python to open the input stream, which happens before your code is compiled, so syntax errors and failed imports end the whole pipeline. The generated source wraps your code in a string; use `--input` to get readable source that you can save, or `--run` to skip the pipeline.

## Options Summary

| Option | Description |
|--------|-------------|
| `-e <code>` | Add Python code; repeat to add snippets in argument order |
| `-n` | Process input line by line (exposes `line` variable) |
| `-l` | Restore normal `print()`; with `-n`, strip line endings |
| `-m <module>`, `--module <module>` | Import a Python module before execution (repeatable) |
| `--input <path>` | Read a file instead of stdin (requires `-e`) |
| `--run` | Execute directly with `python3` (requires `-e`) |

## Development

Run `cargo test --locked` to test the library and CLI. The CLI tests use `python3` and local fixtures only.

## License

Apache License 2.0

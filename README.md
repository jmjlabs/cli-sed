# cli-sed

A streaming Unix `sed` editor in Rust supporting regex substitution (`s/pat/rep/g` with custom delimiters like `s|a|b|g`), line and range addressing (`2p`, `2,4p`), pattern addressing (`/regex/d`, `/regex/s/...`), and quiet mode (`-n`).

---

## Architecture

```text
  script string --> [ parse_script() ]
                         |
                         v
            Command::{Substitute | Print | Delete}
            + Address::{All | Line(n) | Range(a,b) | Pattern(Regex)}
                         |
  files / stdin ---> [ run_sed() line loop ]
                         |
                         +--> address.matches(line_no, text)
                         +--> transform / delete / print
                         +--> default print (unless -n) --> stdout
```

---

## Module Responsibilities

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | `Address` and `Command` AST, expression parser (`parse_script`), and streaming execution engine (`run_sed`). |
| `src/main.rs` | `clap` CLI options (`-n`, `script`, `files`), buffered output, and error reporting. |
| `tests/cli.rs` | End-to-end piped tests for substitution and `-n` range printing. |

---

## Design Decisions & Trade-Offs

- **Dynamic Substitution Delimiters:** `parse_substitute` reads the first character after `s` as the delimiter, so `s|http://|https://|g` works natively without escaping forward slashes.
- **Pre-Compiled AST (`Command` + `Address`):** Parsing the sed script once into typed Rust enums compiles regexes upfront rather than per line.
- **Standard Pattern-Space Semantics:** Matches POSIX `sed` where `-n` suppresses automatic output and `p` explicitly prints matching lines.

---

## Complexity & Performance Profile

| Metric | Complexity / Value | Notes |
| --- | --- | --- |
| Time Complexity | `O(N)` | Single linear streaming pass over `N` bytes. |
| Space Complexity | `O(L)` | Holds one line at a time in memory. |

---

## Usage & Testing

```bash
cargo build --release
echo "foo bar foo" | ./target/release/cli-sed 's/foo/baz/g'
./target/release/cli-sed -n '10,20p' app.log
./target/release/cli-sed '/^#/d' config.toml

make test && make lint
```

---

## Key Engineering Learnings

- **Separating Address Matching from Command Execution:** Modeling `Address` as an orthogonal enum lets `Line`, `Range`, and `Pattern` selectors compose effortlessly with `s`, `p`, and `d`.
- **UTF-8 Safe Delimiter Slicing:** Using `delim.len_utf8()` when slicing past the substitution delimiter avoids panics if a multibyte character is ever used.

# Speed

The table shows Mesquite's parse time divided by the parse time of C tree-sitter
0.25.10 with the same grammar versions. A ratio below 1 means Mesquite was faster.

The C compiler affects parse time. Across all 58 grammars the geometric mean of the
ratios was 0.71 with GCC 13.4, 0.72 with Clang 21.1, and 0.53 with GCC 15.2.

| Grammar | Inputs | GCC 15.2 | GCC 13.4 | Clang 21.1 |
|---|---|---:|---:|---:|
| `astro` | 300 files, 0.3 MB | 0.74 | 0.73 | 0.72 |
| `bash` | 300 files, 1.0 MB | 0.36 | 0.69 | 0.70 |
| `c` | 300 files, 2.2 MB | 0.39 | 0.58 | 0.68 |
| `c_sharp` | 300 files, 4.9 MB | 0.36 | 0.65 | 0.71 |
| `cmake` | 300 files, 0.3 MB | 0.76 | 0.77 | 0.70 |
| `cpp` | 300 files, 4.1 MB | 0.34 | 0.72 | 0.73 |
| `css` | 300 files, 1.4 MB | 0.32 | 0.62 | 0.61 |
| `cuda` | 300 files, 4.3 MB | 0.35 | 0.68 | 0.83 |
| `dart` | 300 files, 3.6 MB | 0.84 | 0.80 | 0.92 |
| `diff` | 300 files, 5.3 MB | 0.75 | 0.76 | 0.71 |
| `dtd` | 49 files, 0.3 MB | 0.82 | 0.83 | 0.78 |
| `elixir` | 300 files, 4.2 MB | 0.34 | 0.79 | 0.75 |
| `elm` | 231 files, 3.4 MB | 0.62 | 0.60 | 0.67 |
| `embedded_template` | 300 files, 0.2 MB | 0.86 | 0.86 | 0.79 |
| `erlang` | 300 files, 5.1 MB | 0.45 | 0.63 | 0.61 |
| `fortran` | 300 files, 4.2 MB | 0.13 | 0.74 | 0.73 |
| `fsharp` | 300 files, 1.7 MB | 0.48 | 0.75 | 0.81 |
| `glsl` | 300 files, 0.4 MB | 0.34 | 0.64 | 0.69 |
| `go` | 300 files, 3.6 MB | 0.69 | 0.66 | 0.80 |
| `graphql` | 300 files, 0.04 MB | 0.29 | 0.66 | 0.61 |
| `haskell` | 300 files, 1.9 MB | 0.90 | 0.88 | 0.93 |
| `hcl` | 300 files, 0.2 MB | 0.85 | 0.86 | 0.72 |
| `html` | 300 files, 6.7 MB | 0.57 | 0.58 | 0.54 |
| `java` | 300 files, 1.7 MB | 0.68 | 0.66 | 0.79 |
| `javascript` | 300 files, 0.3 MB | 0.72 | 0.72 | 0.75 |
| `jsdoc` | 300 files, 0.05 MB | 0.92 | 0.93 | 0.89 |
| `json` | 300 files, 3.1 MB | 0.72 | 0.74 | 0.62 |
| `julia` | 300 files, 5.5 MB | 0.47 | 0.67 | 0.67 |
| `kotlin` | 300 files, 1.2 MB | 0.28 | 0.70 | 0.69 |
| `lua` | 300 files, 5.6 MB | 0.62 | 0.61 | 0.66 |
| `make` | 300 files, 0.5 MB | 0.76 | 0.74 | 0.78 |
| `markdown` | 300 files, 4.1 MB | 0.66 | 0.74 | 0.66 |
| `markdown_inline` | 300 files, 4.1 MB | 0.60 | 1.09 | 1.06 |
| `objc` | 300 files, 3.5 MB | 0.27 | 0.69 | 0.77 |
| `ocaml` | 300 files, 1.8 MB | 0.38 | 0.61 | 0.60 |
| `ocaml_interface` | 300 files, 1.3 MB | 0.44 | 0.59 | 0.62 |
| `odin` | 300 files, 4.0 MB | 0.71 | 0.68 | 0.72 |
| `perl` | 300 files, 2.4 MB | 0.42 | 0.73 | 0.71 |
| `php` | 300 files, 1.8 MB | 0.65 | 0.64 | 0.68 |
| `php_only` | 300 files, 1.8 MB | 0.67 | 0.65 | 0.71 |
| `powershell` | 300 files, 2.3 MB | 0.11 | 0.63 | 0.62 |
| `proto` | 300 files, 1.0 MB | 0.33 | 0.71 | 0.69 |
| `python` | 300 files, 2.2 MB | 0.73 | 0.71 | 0.75 |
| `r` | 300 files, 1.8 MB | 0.71 | 0.68 | 0.72 |
| `ruby` | 300 files, 1.4 MB | 0.49 | 0.62 | 0.64 |
| `rust` | 300 files, 1.7 MB | 0.70 | 0.68 | 0.71 |
| `scala` | 300 files, 0.5 MB | 0.51 | 0.75 | 0.77 |
| `solidity` | 300 files, 1.4 MB | 0.80 | 0.77 | 0.93 |
| `sql` | 300 files, 0.2 MB | 0.67 | 0.61 | 0.77 |
| `svelte` | 300 files, 0.06 MB | 0.86 | 0.85 | 0.84 |
| `swift` | 300 files, 4.5 MB | 0.18 | 0.92 | 0.89 |
| `toml` | 300 files, 0.6 MB | 0.69 | 0.69 | 0.64 |
| `tsx` | 300 files, 1.7 MB | 0.73 | 0.72 | 0.75 |
| `typescript` | 300 files, 2.8 MB | 0.71 | 0.71 | 0.75 |
| `verilog` | 300 files, 2.0 MB | 0.58 | 0.65 | 0.71 |
| `xml` | 300 files, 0.6 MB | 0.74 | 0.76 | 0.62 |
| `yaml` | 300 files, 1.9 MB | 0.64 | 0.65 | 0.62 |
| `zig` | 300 files, 5.2 MB | 0.69 | 0.69 | 0.69 |
| `c` (Linux kernel) | 300 files, 5.7 MB | 0.33 | 0.62 | 0.68 |

Mesquite was faster than all three C builds on 57 grammars. On Markdown's inline
grammar it took 1.09 times as long as the GCC 13.4 build and 1.06 times as long as
the Clang 21.1 build.

## Method

The benchmarks ran on an AMD Ryzen 7 9800X3D (8 cores, 96 MB of L3 cache) with Ubuntu
26.04 and Linux 7.0. Each process ran on its own core with no other workloads on the
machine.

Both libraries used Rust 1.97.1 and Cargo's release profile (`opt-level = 3`, no LTO).
The C library and grammars used their crates' usual settings (`-O3` with assertions
enabled). The three C builds used GCC 15.2 (Ubuntu's default), GCC 13.4, and Clang 21.1.
With `-DNDEBUG` the GCC 15.2 build took 0.98 times as long to parse as it did with
assertions enabled.

Each grammar had up to 300 input files from its test corpus and from real projects in
that language at fixed commits. The benchmark selected files by hashing their paths.
The kernel row used 300 source files from Linux 6.17. The JSDoc inputs were doc
comments from JavaScript and TypeScript files.

Each round used a fresh copy of each binary and ran the libraries in random order.
Each library parsed every file five times with a fresh parser per file. Only parsing
was timed.

The benchmark used the mean parse time for each file. The table shows the median
ratio of Mesquite's time to C's over 20 rounds for each grammar. The overall result
is the median of the 20 per-round geometric means across all 58 grammars, excluding
the kernel row. The 95% interval lies within 0.003 of that result. Comparing C with a
copy of itself gave a ratio of 1.00.

## Memory and startup

Mesquite reads large grammar tables in place from the binary, just as C reads static
arrays. On first use it decodes only the small tables. Across all grammars the first
parse took at most 0.10 ms longer than the second (median 0.04 ms). For C the maximum
was 0.06 ms and the median was 0.03 ms.

A process that parsed one small file with each of the 58 grammars used 55 MB at peak
with Mesquite. With C it used 48 to 66 MB depending on the compiler. Nearly all of
that memory consisted of pages read from the binary. Anonymous memory accounted for
1.4 MB with Mesquite and 0.6 MB with C. With a single grammar (JSON) both libraries
used 4 to 5 MB.

A Mesquite tree used 1.0 to 1.2 times as much memory as a C tree. For example:

| Input | Mesquite | C |
|---|---:|---:|
| 1.8 MB JSON file | 30 MB | 25 MB |
| 1.7 MB C file | 133 MB | 115 MB |

## Binary size

C stores the parse tables for large states as dense arrays. About four in five entries
are zero. Mesquite omits those entries at a cost of about 2% in parse time compared
with dense tables. After stripping, a binary linked with all 58 grammars was 60 MB
with Mesquite and 118 MB with C.

## Reparsing after an append

When an editor or a stream appends text to a file, both libraries use the old tree to
reparse the file. Reparse time increases with file size in both libraries.

| Input | C, GCC 15.2 | C, GCC 13.4 | C, Clang 21.1 | Mesquite |
|---|---:|---:|---:|---:|
| Python, 25 KB | 0.67 ms | 0.68 ms | 0.70 ms | 0.58 ms |
| Python, 100 KB | 2.47 ms | 2.57 ms | 2.62 ms | 2.14 ms |
| Python, 400 KB | 9.53 ms | 10.05 ms | 10.20 ms | 8.42 ms |
| JSON, 25 KB | 0.20 ms | 0.21 ms | 0.12 ms | 0.09 ms |
| JSON, 100 KB | 0.75 ms | 0.77 ms | 0.43 ms | 0.35 ms |
| JSON, 400 KB | 3.08 ms | 3.09 ms | 1.83 ms | 1.53 ms |

Each process timed 750 reparses of generated code on the machine described above.
Each reparse followed a 4-byte append to Python assignments (one per line) or a JSON
array of small objects. The timings include the edit and the time to free the old tree.
The table shows the median of the mean times from 12 processes per library.

## Comparing on your own files

Cargo can rename dependencies, so one program can use both libraries:

```toml
[dependencies]
c_tree_sitter = { package = "tree-sitter", version = "=0.25.10" }
c_rust = { package = "tree-sitter-rust", version = "=0.24.2" }
port_tree_sitter = { package = "mesquite", version = "0.26.1" }
port_rust = { package = "mesquite_rust", version = "0.2.0" }
```

```rust
use std::time::{Duration, Instant};

fn main() {
    let (mut c, mut port) = (Duration::ZERO, Duration::ZERO);
    for path in std::env::args().skip(1) {
        let source = std::fs::read(path).unwrap();

        let mut parser = c_tree_sitter::Parser::new();
        parser.set_language(&c_rust::LANGUAGE.into()).unwrap();
        let start = Instant::now();
        parser.parse(&source, None).unwrap();
        c += start.elapsed();

        let mut parser = port_tree_sitter::Parser::new();
        parser.set_language(&port_rust::LANGUAGE.into()).unwrap();
        let start = Instant::now();
        parser.parse(&source, None).unwrap();
        port += start.elapsed();
    }
    println!("port/C {:.2}", port.as_secs_f64() / c.as_secs_f64());
}
```

Build the program with `cargo build --release` and pass it the files to parse. The C
library requires a C compiler. To get consistent timings, pin the program to one core
(`taskset -c 2 ...`) and run it a few times.

To try Clang, run `CC=clang cargo build --release`. To compare other grammars, use
the crates and constants listed in [grammars.md](grammars.md).

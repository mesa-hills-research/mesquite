<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/mesa-hills-research/mesquite/main/assets/readme-header-dark.svg">
    <img src="https://raw.githubusercontent.com/mesa-hills-research/mesquite/main/assets/readme-header-light.svg" alt="Mesquite" width="412">
  </picture>
</h1>

Mesquite is a pure, safe Rust port of [tree-sitter](https://github.com/tree-sitter/tree-sitter)
0.25.10 and 58 grammars.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="https://raw.githubusercontent.com/mesa-hills-research/mesquite/main/docs/images/mesquite-demo-still.png">
  <img src="https://raw.githubusercontent.com/mesa-hills-research/mesquite/main/docs/images/mesquite-demo.gif" alt="In 1.19 seconds Mesquite highlights all 252,611 lines of SQLite's sqlite3.c as they stream through a terminal." width="830">
</picture>

- Mesquite builds without C sources, build scripts, or a C compiler. Its only external
  dependencies are `regex` and `streaming-iterator`.
- Every crate uses `#![forbid(unsafe_code)]`.
- The `tree_sitter` library follows tree-sitter's Rust API. The grammar crates keep the
  upstream names for libraries and constants (for example, `tree_sitter_rust::LANGUAGE`).
  Most projects can switch to Mesquite by editing only `Cargo.toml`.
- Mesquite omits the C API and WebAssembly support. Its `Parser` is `Send` but not
  `Sync`. See [Differences from tree-sitter 0.25.10](docs/api-differences.md).
- Trees, incremental reparses, query results, and progress callbacks match the C
  library's except for a few [bugs Mesquite fixes](docs/api-differences.md#fixes).

## Languages

Astro, Bash, C, C#, C++, CMake, CSS, CUDA, Dart, Diff, Elixir, Elm, Embedded templates
(ERB, EJS), Erlang, F#, Fortran, GLSL, Go, GraphQL, Haskell, HCL, HTML, Java, JavaScript,
JSDoc, JSON, Julia, Kotlin, Lua, Make, Markdown, Objective-C, OCaml, Odin, Perl, PHP,
PowerShell, Protocol Buffers, Python, R, Ruby, Rust, Scala, Solidity, SQL, Svelte, Swift,
TOML, TypeScript and TSX, Verilog, XML and DTD, YAML, and Zig.

[Grammars](docs/grammars.md) lists each crate with its upstream version and constants.

## Speed

The table compares Mesquite's parse time with C tree-sitter 0.25.10 built with GCC 13.4
or Clang 21.1. Both libraries used the same grammars. A ratio below 1 means Mesquite
was faster.

| Inputs | GCC 13.4 | Clang 21.1 |
|---|---:|---:|
| All 58 grammars (geometric mean) | 0.71 | 0.72 |
| C (Linux kernel) | 0.62 | 0.68 |
| C++ | 0.72 | 0.73 |
| Rust | 0.68 | 0.71 |
| Python | 0.71 | 0.75 |
| TypeScript | 0.71 | 0.75 |
| JavaScript | 0.72 | 0.75 |
| Go | 0.66 | 0.80 |
| Java | 0.66 | 0.79 |

Mesquite was faster on 57 of the 58 grammars. Like C with its static arrays, Mesquite
reads large grammar tables in place from the binary, so the first parse with each
grammar took at most 0.1 ms longer than the second.

See [Speed](docs/speed.md) for results by grammar, memory use, binary size, and reparse
costs. It also describes the machine, the benchmark method, and how to compare the
libraries on your own files.

## Installation

Add the runtime and a grammar crate for each language you parse:

```toml
[dependencies]
mesquite = "0.26.1"
mesquite_rust = "0.2.0"
```

The libraries are still called `tree_sitter` and `tree_sitter_rust`, so you can keep
your `use tree_sitter::...` imports. To keep the upstream dependency names too, rename
the packages in `Cargo.toml`:

```toml
[dependencies]
tree-sitter = { package = "mesquite", version = "0.26.1" }
tree-sitter-rust = { package = "mesquite_rust", version = "0.2.0" }
```

Mesquite 0.26 requires the 0.2 grammar crates because its API uses types from
`mesquite_language` 0.2. All crates use the 2024 edition and require Rust 1.89 or later.

## Usage

```rust
use tree_sitter::{Parser, Query, QueryCursor, StreamingIterator};

let mut parser = Parser::new();
parser
    .set_language(&tree_sitter_rust::LANGUAGE.into())
    .expect("Error loading Rust grammar");
let source = "fn main() {}";
let tree = parser.parse(source, None).unwrap();
assert_eq!(
    tree.root_node().to_sexp(),
    "(source_file (function_item name: (identifier) parameters: (parameters) body: (block)))"
);

let query = Query::new(
    &tree_sitter_rust::LANGUAGE.into(),
    "(function_item name: (identifier) @name)",
)
.unwrap();
let mut cursor = QueryCursor::new();
let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
while let Some(found) = matches.next() {
    for capture in found.captures.iter() {
        println!("{}", capture.node.utf8_text(source.as_bytes()).unwrap());
    }
}
```

## Tests

```sh
cargo test --workspace
```

## License

Mesquite, tree-sitter, and most grammars use the MIT license. Astro, Elixir, Erlang,
and HCL use Apache-2.0. See [NOTICE](NOTICE) for copyright notices and [LICENSE](LICENSE),
`runtime/LICENSE`, `tables/LICENSE`, and `grammars/<key>/LICENSE` for the license texts.

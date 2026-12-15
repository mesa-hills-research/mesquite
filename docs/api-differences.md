# Differences from tree-sitter 0.25.10

This page compares Mesquite with tree-sitter's Rust binding (`binding_rust/lib.rs` at
v0.25.10). The last section lists the [bugs Mesquite fixes](#fixes).

## Not available

- Mesquite omits the C API, including `ffi`, `set_allocator`, `PARSER_HEADER`, and the
  `from_raw` and `into_raw` methods on all types. `LanguageFn` wraps a safe Rust
  function instead of a C function that returns a pointer. You can't use upstream C
  grammars with Mesquite or Mesquite grammars with the C runtime.
- The crates always use `std`. They have no Cargo features or `no_std` build.
- Mesquite lacks the `wasm` feature (`WasmStore`, `WasmError`, `Language::is_wasm`,
  `Parser::set_wasm_store`, and `Parser::take_wasm_store`) and `wasm_stdlib_symbols`.
- `Parser::set_logger` and `Parser::logger` are unavailable. Mesquite defines `LogType`
  but no public API uses it.
- Mesquite omits all three DOT graph methods (`Parser::print_dot_graphs`,
  `Parser::stop_printing_dot_graphs`, and `Tree::print_dot_graph`).
- The parser takes UTF-8 input only. `Node::utf16_text` is available, but tree offsets
  always count UTF-8 bytes. Mesquite omits `Parser::parse_utf16_le` and `parse_utf16_be`
  and their `_with_options` variants, the deprecated `parse_utf16` and `parse_utf16_with`,
  `parse_custom_encoding`, and the `Decode` trait.
- `LookaheadIterator` and `Language::lookahead_iterator` are unavailable.
- Use the progress callback in `ParseOptions` instead of `Parser::cancellation_flag`
  and `set_cancellation_flag`. Both methods are unsafe and deprecated upstream.
- Mesquite omits `LossyUtf8` and the hidden `format_sexp`.
- The grammar crates export their language constants but omit `NODE_TYPES` and
  tree-sitter-md's `parser` feature (`MarkdownParser`). Most also omit query constants
  such as `HIGHLIGHTS_QUERY`, `TAGS_QUERY`, `INJECTIONS_QUERY`, and `LOCALS_QUERY`.
  See [Queries](grammars.md#queries) for the exceptions.

## Different

- `Parser` is `Send` but not `Sync`. Upstream uses `unsafe impl` for both traits.
  You can share a `Mutex<Parser>` across threads but not a `&Parser`.
- `Language` implements `Copy` in addition to upstream's `Clone`. Its `Debug` output
  shows the grammar's name. The `Debug` output for `Tree` shows internal fields.
- `Query::capture_names` returns `Vec<&str>`. The upstream method is a `const fn`
  that returns `&[&str]`.
- `QueryMatch::captures` is a `Vec<QueryCapture>` instead of a slice. On a borrowed
  match, iterate over `&m.captures` or `m.captures.iter()`.
- `QueryMatches` has an inherent `next()` that returns an owned `QueryMatch` (a clone).
  It shadows `StreamingIterator::next`. Call `StreamingIterator::next(&mut matches)` to
  borrow the match instead.
- `QueryCursor::matches_with_options` and `captures_with_options` take
  `QueryCursorOptions<'query>`, so the progress callback must outlive the returned
  iterator.
- `QueryMatch::remove` takes effect when the iterator next advances.
- `Language::version`, `Parser::parse_with`, `Parser::timeout_micros`, and
  `Parser::set_timeout_micros` are deprecated upstream but not in Mesquite.
- The error types always implement `std::error::Error`. Upstream requires the `std`
  feature for these implementations.

## Additional

- `Language` implements `From<&'static LanguageTables>`.
- You can name the iterator types `Children`, `FieldChildren`, and `NodesForCaptureIndex`
  and use the aliases `ChangedRanges`, `ParseProgressCallback`, and
  `QueryProgressCallback`.
- `QueryMatch` implements `Clone`. `LanguageRef`, `TreeCursor`, `ParseState`, and
  `QueryCursorState` implement `Debug`. Both state types also implement `Default`, and
  `LanguageMetadata` derives `Clone`, `Copy`, `Debug`, `Default`, `PartialEq`, `Eq`,
  and `Hash`.

## Fixes

Mesquite matches C's results except for these bugs in the runtime and upstream grammars.

- A lex function or external scanner that keeps advancing at the end of the input
  hangs the C runtime. After 2^20 such advances while lexing one token, Mesquite
  resets the parser and returns `None`. With `panic = "abort"` the process aborts
  with a message instead.
- Astro parses template strings nested inside `${...}` to any depth. The upstream
  scanner recurses once per level and runs out of stack at about 70,000 levels on
  a 2 MB thread stack.
- Mesquite initializes the CMake scanner state to zero and clears the pending token on
  reset. Upstream leaves the state uninitialized and resets only the bracket level, so
  incremental results can vary from run to run.
- The Kotlin scanner handles files that end immediately after an annotation (for
  example, `val a` followed by `@` on the last line). The upstream scanner loops
  forever at the end of the input.
- With 255 or more nested block quotes or list items, the Markdown scanner saves the
  outermost 254 blocks. The parser recovers from the rest. The upstream scanner writes
  past the end of its 1,024-byte buffer.
- The Perl scanner clears `recovery_emitted` on reset and leaves no uninitialized
  padding in the serialized state. Upstream's incremental results can depend on earlier
  parses and vary between processes.

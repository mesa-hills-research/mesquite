//! `tree_sitter_language` defines the data tables Mesquite uses for tree-sitter grammars.
//! Each grammar crate (`mesquite_<key>`) uses this library to decode the converter's
//! output (`tables.bin`) and exports its grammar as a [`LanguageFn`].
//!
//! The types and functions correspond directly to those in tree-sitter's `parser.h`
//! (v0.25.10, ABI 15) so the C runtime code can be translated one to one:
//!
//! | C (`parser.h`)                   | Rust                                          |
//! |----------------------------------|-----------------------------------------------|
//! | `TSSymbol`, `TSStateId`, `TSFieldId` | [`Symbol`], [`StateId`], [`FieldId`]      |
//! | `TSSymbolMetadata`               | [`SymbolMetadata`]                            |
//! | `TSMapSlice` (`TSFieldMapSlice`) | [`MapSlice`]                                  |
//! | `TSFieldMapEntry`                | [`FieldMapEntry`]                             |
//! | `TSLexerMode` (`TSLexMode`)      | [`LexMode`] (`reserved_word_set_id` is 0 for ABI 14) |
//! | `TSCharacterRange`, `set_contains` | [`CharacterRange`], [`set_contains`]        |
//! | `TSParseAction`, `TSParseActionEntry` | [`ParseAction`], [`ParseActionEntry`]    |
//! | `TSLexer`                        | the [`Lexer`] trait                           |
//! | `external_scanner` callbacks     | the [`ExternalScanner`] trait                 |
//! | `TSLanguage`                     | [`LanguageTables`]                            |
//! | `TSLanguageMetadata`             | [`LanguageMetadata`]                          |
//!
//! Mesquite differs from C by design in a few places:
//!
//! - Grammar crates embed the tables as a binary blob instead of large array literals
//!   (see [`LanguageTables::decode`]). On first use the decoder copies the small
//!   arrays into `Vec`s.
//! - The runtime reads the large arrays in place through [`Table`], just as C reads
//!   static arrays. This covers the parse tables, parse actions, lex modes, and primary
//!   states. Unused parts of these tables cost no time or memory during a parse.
//! - Each array has its exact length, so out-of-range reads panic instead of accessing
//!   other memory. `parse_actions` keeps C's layout. Each header precedes its actions
//!   at the offsets used in the parse tables.
//! - Strings are `&str`s. `field_names[0]` is `None` (`NULL` in C).
//! - [`ExternalScannerTables::create`] returns the external scanner as a trait object.
//!   `Drop` replaces C's `destroy`. `serialize` can mutate the scanner state through
//!   `&mut self` just as C can through `void *payload`.
//! - `lex_fn` and `keyword_lex_fn` are Rust functions that take `&mut dyn Lexer`.
#![forbid(unsafe_code)]

use std::fmt;

mod language_fn;
mod table;
pub use language_fn::LanguageFn;
pub use table::{LargeStateWord, LargeStates, Record, Table};

/// A grammar symbol (`TSSymbol`).
pub type Symbol = u16;
/// A parse state (`TSStateId`).
pub type StateId = u16;
/// A field (`TSFieldId`).
pub type FieldId = u16;

/// `ts_builtin_sym_error`: `(TSSymbol)-1`.
pub const BUILTIN_SYM_ERROR: Symbol = Symbol::MAX;
/// `ts_builtin_sym_end`: the end-of-input token.
pub const BUILTIN_SYM_END: Symbol = 0;
/// The buffer size for serializing external scanner state
/// (`TREE_SITTER_SERIALIZATION_BUFFER_SIZE`).
pub const SERIALIZATION_BUFFER_SIZE: usize = 1024;

/// The magic bytes that start a table blob.
pub const BLOB_MAGIC: &[u8; 8] = b"TSPORTTB";
/// The supported blob format version. It changes with the layout so the decoder
/// rejects old blobs with a clear message instead of misinterpreting them. Version 2
/// omits zero entries from the parse table for large states ([`LargeStates`]).
pub const BLOB_FORMAT_VERSION: u32 = 2;

/// `TSSymbolMetadata`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SymbolMetadata {
    pub visible: bool,
    pub named: bool,
    pub supertype: bool,
}

/// `TSMapSlice`: a run of `length` entries starting at `index` in a field or supertype
/// map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MapSlice {
    pub index: u16,
    pub length: u16,
}

/// `TSFieldMapEntry`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FieldMapEntry {
    pub field_id: FieldId,
    pub child_index: u8,
    pub inherited: bool,
}

/// The lexer mode (`TSLexerMode` in ABI 15). ABI 14 uses `TSLexMode` and lacks the
/// `reserved_word_set_id` field. For these grammars the field is 0 here and in the
/// result of the C runtime's `ts_language_lex_mode_for_state`.
///
/// `lex_state` is `StateId::MAX` (`(TSStateId)(-1)`) for states that never lex.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LexMode {
    pub lex_state: u16,
    pub external_lex_state: u16,
    pub reserved_word_set_id: u16,
}

/// `TSCharacterRange`: the inclusive range `start..=end` of code points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CharacterRange {
    pub start: i32,
    pub end: i32,
}

impl CharacterRange {
    /// Creates the inclusive range from `start` to `end`.
    pub const fn new(start: i32, end: i32) -> Self {
        Self { start, end }
    }
}

/// Returns whether `lookahead` falls in any of the sorted, disjoint `ranges`.
/// The binary search probes the same ranges as `set_contains` in `parser.h`.
/// For an empty set this function returns `false`. C reads `ranges[0]` instead
/// (undefined behaviour).
pub fn set_contains(ranges: &[CharacterRange], lookahead: i32) -> bool {
    if ranges.is_empty() {
        return false;
    }
    let mut index = 0usize;
    let mut size = ranges.len();
    while size > 1 {
        let half_size = size / 2;
        let mid_index = index + half_size;
        let range = &ranges[mid_index];
        if lookahead >= range.start && lookahead <= range.end {
            return true;
        } else if lookahead > range.end {
            index = mid_index;
        }
        size -= half_size;
    }
    let range = &ranges[index];
    lookahead >= range.start && lookahead <= range.end
}

/// The `TSParseAction` union represented as an enum. Each variant corresponds to a
/// C `type` value (`TSParseActionTypeShift`, `...Reduce`, `...Accept`, `...Recover`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParseAction {
    /// `SHIFT(state)`, `SHIFT_REPEAT(state)` (`repetition`), or `SHIFT_EXTRA()`
    /// (`extra`, with `state` 0).
    Shift {
        state: StateId,
        extra: bool,
        repetition: bool,
    },
    /// `REDUCE(symbol, child_count, dynamic_precedence, production_id)`.
    Reduce {
        symbol: Symbol,
        child_count: u8,
        dynamic_precedence: i16,
        production_id: u16,
    },
    /// `ACCEPT_INPUT()`.
    Accept,
    /// `RECOVER()`.
    Recover,
}

/// `TSParseActionEntry`: either the header of an action list (`.entry`) or one of the
/// `count` actions that follow it (`.action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParseActionEntry {
    /// `{.entry = {.count, .reusable}}`.
    Header { count: u8, reusable: bool },
    /// An action in the list that starts at the preceding header.
    Action(ParseAction),
}

impl ParseActionEntry {
    /// Returns the action in a [`ParseActionEntry::Action`] entry. Panics on a header.
    /// [`LanguageTables::validate`] checks that each header is followed by `count`
    /// actions.
    pub fn action(&self) -> &ParseAction {
        match self {
            ParseActionEntry::Action(action) => action,
            ParseActionEntry::Header { .. } => {
                panic!("ParseActionEntry::action called on a header entry")
            }
        }
    }
}

/// `TSLanguageMetadata`: the grammar's semantic version (ABI 15 and later).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LanguageMetadata {
    pub major_version: u8,
    pub minor_version: u8,
    pub patch_version: u8,
}

/// The lexer interface for lex functions and external scanners (`TSLexer` in C).
/// Each C callback has a method of the same name. Use [`Lexer::lookahead`] to read
/// `lexer->lookahead` and [`Lexer::result_symbol`] and [`Lexer::set_result_symbol`]
/// to read and write `lexer->result_symbol`.
pub trait Lexer {
    /// Returns the current code point (`lexer->lookahead`) or 0 at the end of input.
    fn lookahead(&self) -> i32;
    /// Returns the symbol of the token being lexed (`lexer->result_symbol`).
    fn result_symbol(&self) -> Symbol;
    /// Sets `lexer->result_symbol`.
    fn set_result_symbol(&mut self, symbol: Symbol);
    /// Advances to the next code point (`lexer->advance(lexer, skip)`). If `skip` is
    /// true, the current code point counts as whitespace outside the token.
    fn advance(&mut self, skip: bool);
    /// Marks the current position as the end of the token (`lexer->mark_end(lexer)`).
    fn mark_end(&mut self);
    /// Implements `ACCEPT_TOKEN(symbol)` for generated lexers by calling
    /// [`Lexer::set_result_symbol`] and then [`Lexer::mark_end`].
    fn accept_token(&mut self, symbol: Symbol) {
        self.set_result_symbol(symbol);
        self.mark_end();
    }
    /// Returns the current column (`lexer->get_column(lexer)`).
    fn get_column(&mut self) -> u32;
    /// Returns whether the lexer is at the start of an included range
    /// (`lexer->is_at_included_range_start(lexer)`).
    fn is_at_included_range_start(&self) -> bool;
    /// Returns whether the lexer is at the end of input (`lexer->eof(lexer)`).
    fn eof(&self) -> bool;
    /// Logs a debug message (`lexer->log(lexer, format, ...)`). The default
    /// implementation does nothing.
    fn log(&mut self, _args: fmt::Arguments<'_>) {}
}

/// A grammar's lex function (`bool (*lex_fn)(TSLexer *, TSStateId)`). It lexes one
/// token starting in `state` and returns whether it accepted a token.
pub type LexFn = fn(&mut dyn Lexer, StateId) -> bool;

/// A function that creates a grammar's external scanner (C's `external_scanner.create`).
pub type ScannerCreateFn = fn() -> Box<dyn ExternalScanner>;

/// An external scanner with the same `scan`, `serialize`, and `deserialize` callbacks
/// as a C scanner. The scanner keeps its state in `self` instead of C's `void *payload`.
/// Dropping the scanner replaces `destroy`.
pub trait ExternalScanner: Send {
    /// Scans for an external token (`scan(payload, lexer, valid_symbols)`).
    /// `valid_symbols` has `external_token_count` flags, one per external token in
    /// the order of the grammar's external token enum.
    fn scan(&mut self, lexer: &mut dyn Lexer, valid_symbols: &[bool]) -> bool;
    /// Writes the scanner state into `buffer` and returns the number of bytes written
    /// (`serialize(payload, buffer)`). The buffer holds [`SERIALIZATION_BUFFER_SIZE`]
    /// bytes.
    fn serialize(&mut self, buffer: &mut [u8]) -> usize;
    /// Restores the state saved by `serialize` (`deserialize(payload, buffer, length)`).
    /// An empty `buffer` resets the scanner.
    fn deserialize(&mut self, buffer: &[u8]);
}

/// The `external_scanner` part of `TSLanguage`.
#[derive(Clone)]
pub struct ExternalScannerTables {
    /// The flattened `external_scanner.states` array. Row `i` marks valid external
    /// tokens for external lex state `i`. To read it, use
    /// `states[i * external_token_count..][..external_token_count]`. All entries
    /// in row 0 are `false`.
    pub states: Vec<bool>,
    /// `external_scanner.symbol_map`: the grammar symbol of each external token.
    pub symbol_map: Vec<Symbol>,
    /// The scanner constructor (C's `create`).
    pub create: ScannerCreateFn,
}

/// All tables for one grammar. The fields have the same names as in C's `TSLanguage`.
#[derive(Clone)]
pub struct LanguageTables {
    /// The ABI version (14 or 15). C calls it `version` in ABI 14 and `abi_version`
    /// in ABI 15.
    pub abi_version: u32,
    /// The grammar's `name` in ABI 15 or `None` in ABI 14.
    pub name: Option<&'static str>,
    /// The grammar's `metadata` in ABI 15 or `None` in ABI 14.
    pub metadata: Option<LanguageMetadata>,
    pub symbol_count: u32,
    pub alias_count: u32,
    pub token_count: u32,
    pub external_token_count: u32,
    pub state_count: u32,
    pub large_state_count: u32,
    pub production_id_count: u32,
    pub field_count: u32,
    pub max_alias_sequence_length: u16,
    /// The nonzero entries of C's `parse_table` of `large_state_count * symbol_count`
    /// values. Look up an entry with `parse_table.get(state, symbol)`.
    pub parse_table: LargeStates,
    /// The `small_parse_table` starts each small state with a group count. Each
    /// group contains a value, a symbol count, and that many symbols.
    pub small_parse_table: Table<u16>,
    /// `small_parse_table_map`: the offset in `small_parse_table` of each small state
    /// (`state - large_state_count`).
    pub small_parse_table_map: Table<u32>,
    /// The `parse_actions` array uses the same offsets as C. Each terminal entry in
    /// the parse tables indexes a [`ParseActionEntry::Header`] followed by `count`
    /// actions. See [`LanguageTables::action_list`].
    pub parse_actions: Table<ParseActionEntry>,
    /// `symbol_names`: `symbol_count + alias_count` names.
    pub symbol_names: Vec<&'static str>,
    /// An array of `field_count + 1` names with `None` at `field_names[0]`.
    /// The array is empty when `field_count` is 0.
    pub field_names: Vec<Option<&'static str>>,
    /// `field_map_slices`: one per production id (empty when `field_count` is 0).
    pub field_map_slices: Vec<MapSlice>,
    pub field_map_entries: Vec<FieldMapEntry>,
    /// `symbol_metadata`: `symbol_count + alias_count` entries.
    pub symbol_metadata: Vec<SymbolMetadata>,
    /// `public_symbol_map`: `symbol_count + alias_count` entries.
    pub public_symbol_map: Vec<Symbol>,
    /// The C `alias_map` layout consists of runs of `symbol, count, aliases...`
    /// followed by a final 0.
    pub alias_map: Vec<u16>,
    /// `alias_sequences`: `production_id_count * max_alias_sequence_length` symbols.
    pub alias_sequences: Vec<Symbol>,
    /// `lex_modes`: one per state.
    pub lex_modes: Table<LexMode>,
    /// `lex_fn`.
    pub lex_fn: LexFn,
    /// `keyword_lex_fn` (`None` when C has NULL). The runtime calls it with state 0.
    pub keyword_lex_fn: Option<LexFn>,
    pub keyword_capture_token: Symbol,
    /// `external_scanner` (`None` when the grammar has no external tokens).
    pub external_scanner: Option<ExternalScannerTables>,
    /// `primary_state_ids`: one per state.
    pub primary_state_ids: Table<StateId>,
    /// The ABI 15 `reserved_words` sets indexed by `LexMode::reserved_word_set_id`.
    /// Each set has room for `max_reserved_word_set_size` symbols. Shorter sets end
    /// with 0. The array is empty when `max_reserved_word_set_size` is 0.
    pub reserved_words: Vec<Symbol>,
    pub max_reserved_word_set_size: u16,
    /// The `supertype_count` from ABI 15 or 0 in ABI 14.
    pub supertype_count: u32,
    /// `supertype_symbols`: `supertype_count` symbols.
    pub supertype_symbols: Vec<Symbol>,
    /// `supertype_map_slices`: indexed by supertype symbol (one past the largest).
    pub supertype_map_slices: Vec<MapSlice>,
    pub supertype_map_entries: Vec<Symbol>,
}

impl fmt::Debug for LanguageTables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LanguageTables")
            .field("abi_version", &self.abi_version)
            .field("name", &self.name)
            .field("symbol_count", &self.symbol_count)
            .field("token_count", &self.token_count)
            .field("external_token_count", &self.external_token_count)
            .field("state_count", &self.state_count)
            .field("large_state_count", &self.large_state_count)
            .field("parse_actions", &self.parse_actions.len())
            .finish_non_exhaustive()
    }
}

/// Why a table blob could not be decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DecodeError {}

fn fail<T>(message: impl Into<String>) -> Result<T, DecodeError> {
    Err(DecodeError(message.into()))
}

impl LanguageTables {
    /// Returns `(reusable, actions)` for the list at `parse_actions[index]`. Use
    /// the terminal's parse table entry as `index`. It points to the header just
    /// before the `count` actions in the list. C reads `parse_actions[index].entry`
    /// and then `(const TSParseAction *)(entry + 1)`.
    ///
    /// Panics if `index` doesn't point to a header.
    pub fn action_list(&self, index: usize) -> (bool, Table<ParseAction>) {
        match self.parse_actions.get(index) {
            ParseActionEntry::Header { count, reusable } => (
                reusable,
                Table::from_records(
                    &self.parse_actions.records()[index + 1..index + 1 + count as usize],
                ),
            ),
            ParseActionEntry::Action(_) => {
                panic!("parse_actions[{index}] is an action, not the header of a list")
            }
        }
    }

    /// Reads the converter's table blob and attaches the grammar's lex functions and
    /// external scanner. The decoder copies the small tables and leaves the large
    /// ones in `blob`.
    ///
    /// The decoder checks the blob's layout and each array's length against the
    /// corresponding counts. To check the values too, call [`LanguageTables::validate`].
    /// Each grammar crate's tests run this check on its blob.
    ///
    /// Panics with a diagnostic message if the blob is malformed or uses a different
    /// format version. A missing or unexpected keyword lex function or external
    /// scanner also causes a panic.
    pub fn decode(
        blob: &'static [u8],
        lex_fn: LexFn,
        keyword_lex_fn: Option<LexFn>,
        scanner_create: Option<ScannerCreateFn>,
    ) -> LanguageTables {
        match Self::try_decode(blob, lex_fn, keyword_lex_fn, scanner_create) {
            Ok(tables) => tables,
            Err(error) => panic!("invalid grammar table blob: {error}"),
        }
    }

    /// Decodes a blob like [`LanguageTables::decode`] but returns an error instead
    /// of panicking.
    pub fn try_decode(
        blob: &'static [u8],
        lex_fn: LexFn,
        keyword_lex_fn: Option<LexFn>,
        scanner_create: Option<ScannerCreateFn>,
    ) -> Result<LanguageTables, DecodeError> {
        let mut r = Reader { data: blob, pos: 0 };
        let magic = r.take(BLOB_MAGIC.len())?;
        if magic != BLOB_MAGIC {
            return fail("not a grammar table blob (bad magic bytes)");
        }
        let version = r.u32()?;
        if version != BLOB_FORMAT_VERSION {
            return fail(format!(
                "blob format version {version}, but this tree_sitter_language decodes version \
                 {BLOB_FORMAT_VERSION}; regenerate the grammar crates with the converter"
            ));
        }

        r.tag(b"HEAD")?;
        let abi_version = r.u32()?;
        let symbol_count = r.u32()?;
        let alias_count = r.u32()?;
        let token_count = r.u32()?;
        let external_token_count = r.u32()?;
        let state_count = r.u32()?;
        let large_state_count = r.u32()?;
        let production_id_count = r.u32()?;
        let field_count = r.u32()?;
        let max_alias_sequence_length = r.u16()?;
        let keyword_capture_token = r.u16()?;
        let max_reserved_word_set_size = r.u16()?;
        let supertype_count = r.u32()?;
        let has_keyword_lex_fn = r.bool()?;
        let has_external_scanner = r.bool()?;

        r.tag(b"NAME")?;
        let name = if r.bool()? { Some(r.string()?) } else { None };
        let metadata = if r.bool()? {
            Some(LanguageMetadata {
                major_version: r.u8()?,
                minor_version: r.u8()?,
                patch_version: r.u8()?,
            })
        } else {
            None
        };

        r.tag(b"PTBL")?;
        let parse_table = LargeStates {
            words: r.table()?,
            values: r.table()?,
            words_per_state: symbol_count.div_ceil(64) as usize,
        };
        r.tag(b"SPTB")?;
        let small_parse_table = r.table()?;
        r.tag(b"SPTM")?;
        let small_parse_table_map = r.table()?;
        r.tag(b"PACT")?;
        let parse_actions = r.table()?;
        r.tag(b"SYMN")?;
        let symbol_names = r.vec(Reader::string, 4)?;
        r.tag(b"FLDN")?;
        let field_names = r.vec(
            |r| {
                if r.bool()? {
                    Ok(Some(r.string()?))
                } else {
                    Ok(None)
                }
            },
            1,
        )?;
        r.tag(b"FMSL")?;
        let field_map_slices = r.vec(Reader::map_slice, 4)?;
        r.tag(b"FMEN")?;
        let field_map_entries = r.vec(
            |r| {
                Ok(FieldMapEntry {
                    field_id: r.u16()?,
                    child_index: r.u8()?,
                    inherited: r.bool()?,
                })
            },
            4,
        )?;
        r.tag(b"SYMD")?;
        let symbol_metadata = r.vec(
            |r| {
                let bits = r.u8()?;
                if bits & !7 != 0 {
                    return fail(format!("symbol metadata byte {bits:#x} has unknown bits"));
                }
                Ok(SymbolMetadata {
                    visible: bits & 1 != 0,
                    named: bits & 2 != 0,
                    supertype: bits & 4 != 0,
                })
            },
            1,
        )?;
        r.tag(b"PSYM")?;
        let public_symbol_map = r.vec(Reader::u16, 2)?;
        r.tag(b"ALMP")?;
        let alias_map = r.vec(Reader::u16, 2)?;
        r.tag(b"ALSQ")?;
        let alias_sequences = r.vec(Reader::u16, 2)?;
        r.tag(b"LEXM")?;
        let lex_modes = r.table()?;
        r.tag(b"EXTS")?;
        let external_states = r.vec(Reader::bool, 1)?;
        let external_symbol_map = r.vec(Reader::u16, 2)?;
        r.tag(b"PRIM")?;
        let primary_state_ids = r.table()?;
        r.tag(b"RSVW")?;
        let reserved_words = r.vec(Reader::u16, 2)?;
        r.tag(b"SUPT")?;
        let supertype_symbols = r.vec(Reader::u16, 2)?;
        let supertype_map_slices = r.vec(Reader::map_slice, 4)?;
        let supertype_map_entries = r.vec(Reader::u16, 2)?;
        r.tag(b"END.")?;
        if r.pos != blob.len() {
            return fail(format!(
                "{} bytes left over after the end marker",
                blob.len() - r.pos
            ));
        }

        if has_keyword_lex_fn != keyword_lex_fn.is_some() {
            return fail(if has_keyword_lex_fn {
                "the tables have a keyword lex function but none was given"
            } else {
                "a keyword lex function was given but the tables have none"
            });
        }
        let external_scanner = match (has_external_scanner, scanner_create) {
            (true, Some(create)) => Some(ExternalScannerTables {
                states: external_states,
                symbol_map: external_symbol_map,
                create,
            }),
            (false, None) => {
                if !external_states.is_empty() || !external_symbol_map.is_empty() {
                    return fail("external scanner tables present without a scanner");
                }
                None
            }
            (true, None) => {
                return fail(
                    "the tables have an external scanner but no create function was given",
                );
            }
            (false, Some(_)) => {
                return fail("an external scanner was given but the tables have none");
            }
        };

        let tables = LanguageTables {
            abi_version,
            name,
            metadata,
            symbol_count,
            alias_count,
            token_count,
            external_token_count,
            state_count,
            large_state_count,
            production_id_count,
            field_count,
            max_alias_sequence_length,
            parse_table,
            small_parse_table,
            small_parse_table_map,
            parse_actions,
            symbol_names,
            field_names,
            field_map_slices,
            field_map_entries,
            symbol_metadata,
            public_symbol_map,
            alias_map,
            alias_sequences,
            lex_modes,
            lex_fn,
            keyword_lex_fn,
            keyword_capture_token,
            external_scanner,
            primary_state_ids,
            reserved_words,
            max_reserved_word_set_size,
            supertype_count,
            supertype_symbols,
            supertype_map_slices,
            supertype_map_entries,
        };
        tables.check(false)?;
        Ok(tables)
    }

    /// Checks the tables for consistency. The runtime can index the tables the
    /// same way C does without panicking if these conditions hold:
    ///
    /// - Each array's length matches its counts.
    /// - Every offset and index falls within the corresponding array.
    /// - `parse_actions` consists of headers followed by their actions. Each action
    ///   is well formed.
    /// - Every terminal entry in the parse tables points to a header.
    ///
    /// Validation reads every value, so it runs in the grammar crates' tests rather
    /// than on first use of a grammar.
    pub fn validate(&self) -> Result<(), DecodeError> {
        self.check(true)
    }

    /// Checks the array lengths for [`LanguageTables::validate`]. When `values` is
    /// true, also checks their contents.
    fn check(&self, values: bool) -> Result<(), DecodeError> {
        let check = |ok: bool, what: String| if ok { Ok(()) } else { fail(what) };
        if !(14..=15).contains(&self.abi_version) {
            return fail(format!(
                "ABI version {} (only 14 and 15 are supported)",
                self.abi_version
            ));
        }
        let abi15 = self.abi_version >= 15;
        check(
            abi15 == self.name.is_some() && abi15 == self.metadata.is_some(),
            "name and metadata must be present exactly for ABI 15".into(),
        )?;
        let symbols = self.symbol_count as usize;
        let all_symbols = symbols + self.alias_count as usize;
        let states = self.state_count as usize;
        let large = self.large_state_count as usize;
        check(
            self.token_count <= self.symbol_count && large <= states && states <= 1 << 16,
            format!(
                "counts out of range: {} tokens, {} symbols, {large} large of {states} states",
                self.token_count, self.symbol_count
            ),
        )?;
        let len = |name: &str, actual: usize, expected: usize| {
            check(
                actual == expected,
                format!("{name} has {actual} entries, expected {expected}"),
            )
        };
        len(
            "parse_table.words",
            self.parse_table.words.len(),
            large * self.parse_table.words_per_state,
        )?;
        check(
            self.parse_table.words_per_state == symbols.div_ceil(64),
            "parse_table.words_per_state does not match symbol_count".into(),
        )?;
        len(
            "small_parse_table_map",
            self.small_parse_table_map.len(),
            states - large,
        )?;
        len("symbol_names", self.symbol_names.len(), all_symbols)?;
        len("symbol_metadata", self.symbol_metadata.len(), all_symbols)?;
        len(
            "public_symbol_map",
            self.public_symbol_map.len(),
            all_symbols,
        )?;
        len("lex_modes", self.lex_modes.len(), states)?;
        len("primary_state_ids", self.primary_state_ids.len(), states)?;
        len(
            "alias_sequences",
            self.alias_sequences.len(),
            self.production_id_count as usize * self.max_alias_sequence_length as usize,
        )?;
        check(
            (self.keyword_capture_token as usize) < symbols,
            format!(
                "keyword_capture_token {} is not a symbol",
                self.keyword_capture_token
            ),
        )?;
        if values {
            check(
                self.public_symbol_map
                    .iter()
                    .chain(&self.alias_sequences)
                    .all(|&s| (s as usize) < all_symbols),
                "public_symbol_map or alias_sequences names an unknown symbol".into(),
            )?;
            check(
                self.primary_state_ids.iter().all(|s| (s as usize) < states),
                "primary_state_ids names an unknown state".into(),
            )?;
            self.check_parse_tables()?;
        }

        if self.field_count == 0 {
            check(
                self.field_names.len() <= 1
                    && self.field_map_slices.is_empty()
                    && self.field_map_entries.is_empty(),
                "field tables present with field_count 0".into(),
            )?;
        } else {
            len(
                "field_names",
                self.field_names.len(),
                self.field_count as usize + 1,
            )?;
            check(
                self.field_names[0].is_none() && self.field_names[1..].iter().all(Option::is_some),
                "field_names[0] must be None and the others Some".into(),
            )?;
            len(
                "field_map_slices",
                self.field_map_slices.len(),
                self.production_id_count as usize,
            )?;
        }
        check(
            self.field_map_slices
                .iter()
                .all(|s| s.index as usize + s.length as usize <= self.field_map_entries.len())
                && self
                    .field_map_entries
                    .iter()
                    .all(|e| e.field_id >= 1 && e.field_id as u32 <= self.field_count),
            "field map slices or entries out of range".into(),
        )?;

        // Aliases: runs of `symbol, count, aliases...` ended by 0.
        let mut p = 0;
        loop {
            match self.alias_map.get(p) {
                None => return fail("alias_map has no 0 terminator"),
                Some(0) => {
                    len("alias_map", self.alias_map.len(), p + 1)?;
                    break;
                }
                Some(_) => {
                    let count = *self
                        .alias_map
                        .get(p + 1)
                        .ok_or_else(|| DecodeError("alias_map ends inside a run".into()))?;
                    p += 2 + count as usize;
                }
            }
        }

        match &self.external_scanner {
            None => check(
                self.external_token_count == 0
                    && (!values || self.lex_modes.iter().all(|m| m.external_lex_state == 0)),
                "external tokens or external lex states without an external scanner".into(),
            )?,
            Some(scanner) => {
                let tokens = self.external_token_count as usize;
                check(
                    tokens > 0,
                    "an external scanner with no external tokens".into(),
                )?;
                len(
                    "external_scanner.symbol_map",
                    scanner.symbol_map.len(),
                    tokens,
                )?;
                check(
                    scanner.states.len().is_multiple_of(tokens) && !scanner.states.is_empty(),
                    "external_scanner.states is not a whole number of rows".into(),
                )?;
                let rows = scanner.states.len() / tokens;
                check(
                    !values
                        || self
                            .lex_modes
                            .iter()
                            .all(|m| (m.external_lex_state as usize) < rows),
                    "a lex mode names an unknown external lex state".into(),
                )?;
                check(
                    scanner.symbol_map.iter().all(|&s| (s as usize) < symbols),
                    "external_scanner.symbol_map names an unknown symbol".into(),
                )?;
            }
        }

        // Reserved words (ABI 15).
        let set_size = self.max_reserved_word_set_size as usize;
        if set_size == 0 {
            check(
                self.reserved_words.is_empty(),
                "reserved words with max_reserved_word_set_size 0".into(),
            )?;
        } else {
            check(
                abi15 && self.reserved_words.len().is_multiple_of(set_size),
                "reserved_words is not a whole number of sets".into(),
            )?;
            let sets = self.reserved_words.len() / set_size;
            check(
                !values
                    || self
                        .lex_modes
                        .iter()
                        .all(|m| (m.reserved_word_set_id as usize) < sets),
                "a lex mode names an unknown reserved word set".into(),
            )?;
        }
        if !abi15 && values {
            check(
                self.lex_modes.iter().all(|m| m.reserved_word_set_id == 0),
                "ABI-14 lex modes with reserved word sets".into(),
            )?;
        }

        // Supertypes (ABI 15).
        len(
            "supertype_symbols",
            self.supertype_symbols.len(),
            self.supertype_count as usize,
        )?;
        let slices_needed = self
            .supertype_symbols
            .iter()
            .map(|&s| s as usize + 1)
            .max()
            .unwrap_or(0);
        len(
            "supertype_map_slices",
            self.supertype_map_slices.len(),
            slices_needed,
        )?;
        check(
            self.supertype_map_slices
                .iter()
                .all(|s| s.index as usize + s.length as usize <= self.supertype_map_entries.len())
                && self
                    .supertype_map_entries
                    .iter()
                    .all(|&s| (s as usize) < all_symbols),
            "supertype map slices or entries out of range".into(),
        )?;
        Ok(())
    }

    /// Checks the values in the parse tables and parse actions.
    fn check_parse_tables(&self) -> Result<(), DecodeError> {
        let check = |ok: bool, what: String| if ok { Ok(()) } else { fail(what) };
        let symbols = self.symbol_count as usize;
        let states = self.state_count as usize;
        let large = self.large_state_count as usize;

        // Each header precedes the actions in its list.
        let records = self.parse_actions.records();
        let mut is_header = vec![false; records.len()];
        let mut pos = 0;
        while pos < records.len() {
            let [kind, count, rest @ ..] = records[pos];
            check(
                kind == 0 && matches!(rest, [0 | 1, 0, 0, 0, 0, 0]),
                format!("parse_actions[{pos}] should be a header"),
            )?;
            is_header[pos] = true;
            let end = pos + 1 + count as usize;
            if end > records.len() {
                return fail(format!("the action list at {pos} runs past the end"));
            }
            for record in &records[pos + 1..end] {
                let field = |i: usize| u16::from_le_bytes([record[i], record[i + 1]]);
                let ok = match record[0] {
                    1 => {
                        record[1] == 0
                            && (field(2) as usize) < states
                            && field(4) <= 1
                            && field(6) <= 1
                    }
                    2 => {
                        (field(2) as usize) < symbols
                            && u32::from(field(6)) < self.production_id_count.max(1)
                    }
                    3 | 4 => record[1..] == [0; 7],
                    _ => false,
                };
                check(
                    ok,
                    format!("the action list at {pos} holds a malformed action {record:?}"),
                )?;
            }
            pos = end;
        }
        let check_value = |state: usize, symbol: u16, value: u16| {
            if (symbol as u32) < self.token_count {
                check(
                    is_header.get(value as usize).copied().unwrap_or(false),
                    format!(
                        "state {state}, terminal {symbol}: {value} is not an action list header"
                    ),
                )
            } else {
                check(
                    (value as usize) < states,
                    format!("state {state}, symbol {symbol}: unknown successor state {value}"),
                )
            }
        };
        let mut values = 0usize;
        for (i, word) in self.parse_table.words.iter().enumerate() {
            let first_symbol = i % self.parse_table.words_per_state * 64;
            check(
                word.rank as usize == values
                    && (first_symbol + 64 <= symbols || word.bits >> (symbols - first_symbol) == 0),
                format!("parse_table word {i} has a wrong rank or a symbol past the end"),
            )?;
            values += word.bits.count_ones() as usize;
        }
        check(
            values == self.parse_table.values.len(),
            format!(
                "parse_table marks {values} values but holds {}",
                self.parse_table.values.len()
            ),
        )?;
        for state in 0..large {
            for symbol in 0..symbols {
                let value = self.parse_table.get(state, symbol);
                check_value(state, symbol as u16, value)?;
            }
        }
        let table = self.small_parse_table;
        for (i, offset) in self.small_parse_table_map.iter().enumerate() {
            let state = large + i;
            let mut p = offset as usize;
            let mut read = || {
                let value = (p < table.len()).then(|| table.get(p));
                p += 1;
                value.ok_or_else(|| {
                    DecodeError(format!("small state {state} runs past small_parse_table"))
                })
            };
            let groups = read()?;
            for _ in 0..groups {
                let value = read()?;
                let count = read()?;
                for _ in 0..count {
                    let symbol = read()?;
                    check(
                        (symbol as usize) < symbols,
                        format!("small state {state}: unknown symbol {symbol}"),
                    )?;
                    check_value(state, symbol, value)?;
                }
            }
        }
        Ok(())
    }
}

/// A reader for the little-endian blob format written by the converter's `blob.rs`.
struct Reader {
    data: &'static [u8],
    pos: usize,
}

impl Reader {
    fn take(&mut self, n: usize) -> Result<&'static [u8], DecodeError> {
        match self.data.get(self.pos..self.pos + n) {
            Some(bytes) => {
                self.pos += n;
                Ok(bytes)
            }
            None => fail(format!("blob truncated at byte {}", self.pos)),
        }
    }

    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => fail(format!("byte {other} at {} is not a bool", self.pos - 1)),
        }
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn tag(&mut self, expected: &[u8; 4]) -> Result<(), DecodeError> {
        let at = self.pos;
        let found = self.take(4)?;
        if found != expected {
            return fail(format!(
                "expected section {:?} at byte {at}, found {:?}",
                String::from_utf8_lossy(expected),
                String::from_utf8_lossy(found)
            ));
        }
        Ok(())
    }

    fn string(&mut self) -> Result<&'static str, DecodeError> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .or_else(|_| fail(format!("string before byte {} is not UTF-8", self.pos)))
    }

    /// Reads a `u32` count and returns a view of that many records in place.
    fn table<T: Record>(&mut self) -> Result<Table<T>, DecodeError> {
        let count = self.u32()? as usize;
        let size = size_of::<T::Bytes>();
        match count.checked_mul(size) {
            Some(len) if len <= self.data.len() - self.pos => {
                Ok(Table::from_bytes(self.take(len)?))
            }
            _ => fail(format!(
                "array of {count} records at byte {} overruns the blob",
                self.pos
            )),
        }
    }

    /// Reads a `u32` count followed by that many items. Each item takes at least
    /// `min_size` bytes.
    fn vec<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, DecodeError>,
        min_size: usize,
    ) -> Result<Vec<T>, DecodeError> {
        let count = self.u32()? as usize;
        if count.saturating_mul(min_size) > self.data.len() - self.pos {
            return fail(format!(
                "array of {count} items at byte {} overruns the blob",
                self.pos
            ));
        }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(item(self)?);
        }
        Ok(items)
    }

    fn map_slice(&mut self) -> Result<MapSlice, DecodeError> {
        Ok(MapSlice {
            index: self.u16()?,
            length: self.u16()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(pairs: &[(i32, i32)]) -> Vec<CharacterRange> {
        pairs
            .iter()
            .map(|&(a, b)| CharacterRange::new(a, b))
            .collect()
    }

    #[test]
    fn set_contains_matches_a_linear_scan() {
        let sets = [
            ranges(&[(10, 10)]),
            ranges(&[(1, 3), (5, 5)]),
            ranges(&[(36, 36), (48, 57), (65, 90), (92, 92), (95, 95), (97, 122)]),
            ranges(&[
                (0, 0),
                (2, 4),
                (7, 7),
                (9, 20),
                (30, 31),
                (40, 50),
                (60, 60),
            ]),
        ];
        for set in &sets {
            for lookahead in -2..130 {
                let linear = set
                    .iter()
                    .any(|r| r.start <= lookahead && lookahead <= r.end);
                assert_eq!(set_contains(set, lookahead), linear, "{set:?} {lookahead}");
            }
        }
        assert!(!set_contains(&[], 0));
    }

    #[test]
    fn decode_rejects_foreign_and_truncated_blobs() {
        fn lex(_: &mut dyn Lexer, _: StateId) -> bool {
            false
        }
        let error = LanguageTables::try_decode(b"nope", lex, None, None).unwrap_err();
        assert!(
            error.0.contains("truncated") || error.0.contains("magic"),
            "{error}"
        );
        let mut blob = BLOB_MAGIC.to_vec();
        blob.extend_from_slice(&99u32.to_le_bytes());
        let error = LanguageTables::try_decode(blob.leak(), lex, None, None).unwrap_err();
        assert!(error.0.contains("format version 99"), "{error}");
    }

    #[test]
    fn action_entry_accessors() {
        let entry = ParseActionEntry::Action(ParseAction::Accept);
        assert_eq!(entry.action(), &ParseAction::Accept);
    }
}

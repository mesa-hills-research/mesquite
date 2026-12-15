//! A Rust translation of the external HTML scanner in `src/scanner.c` and
//! `src/tag.h`.

use tree_sitter_language::{ExternalScanner, Lexer, SERIALIZATION_BUFFER_SIZE};

// External token indices, in the order of the C TokenType enum.
const START_TAG_NAME: usize = 0;
const SCRIPT_START_TAG_NAME: usize = 1;
const STYLE_START_TAG_NAME: usize = 2;
const END_TAG_NAME: usize = 3;
const ERRONEOUS_END_TAG_NAME: usize = 4;
const SELF_CLOSING_TAG_DELIMITER: usize = 5;
const IMPLICIT_END_TAG: usize = 6;
const RAW_TEXT: usize = 7;
const COMMENT: usize = 8;

// Keep the serialized discriminants and the name map in the same order as tag.h.
// The two sentinels have no name-map entry. The array also permits decoding the
// discriminants without an unsafe integer-to-enum conversion.
macro_rules! tag_types {
    ($($variant:ident $(: $name:literal)?),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        enum TagType {
            $($variant),*
        }

        impl TagType {
            fn from_byte(byte: u8) -> Self {
                const TYPES: &[TagType] = &[$(TagType::$variant),*];
                TYPES[usize::from(byte)]
            }

            fn name(self) -> &'static [u8] {
                // Closing tags need one indexed spelling lookup, not a large
                // switch over every builtin. Sentinels retain empty spellings.
                const NAMES: &[&[u8]] = &{
                    let mut names: [&[u8]; TagType::End as usize + 1] = [&[]; TagType::End as usize + 1];
                    $($(names[TagType::$variant as usize] = $name;)?)*
                    names
                };
                NAMES[self as usize]
            }

            fn for_name(name: &[u8]) -> Self {
                // A byte-slice match lets the compiler dispatch by length and
                // bytes instead of searching all 126 entries for every tag.
                match name {
                    $($($name => Self::$variant,)?)*
                    _ => Self::Custom,
                }
            }
        }

        #[cfg(test)]
        const TAG_TYPES_BY_TAG_NAME: &[(&[u8], TagType)] = &[
            $($(($name, TagType::$variant),)?)*
        ];
    };
}

tag_types! {
    Area: b"AREA",
    Base: b"BASE",
    Basefont: b"BASEFONT",
    Bgsound: b"BGSOUND",
    Br: b"BR",
    Col: b"COL",
    Command: b"COMMAND",
    Embed: b"EMBED",
    Frame: b"FRAME",
    Hr: b"HR",
    Image: b"IMAGE",
    Img: b"IMG",
    Input: b"INPUT",
    Isindex: b"ISINDEX",
    Keygen: b"KEYGEN",
    Link: b"LINK",
    Menuitem: b"MENUITEM",
    Meta: b"META",
    Nextid: b"NEXTID",
    Param: b"PARAM",
    Source: b"SOURCE",
    Track: b"TRACK",
    Wbr: b"WBR",
    EndOfVoidTags,

    A: b"A",
    Abbr: b"ABBR",
    Address: b"ADDRESS",
    Article: b"ARTICLE",
    Aside: b"ASIDE",
    Audio: b"AUDIO",
    B: b"B",
    Bdi: b"BDI",
    Bdo: b"BDO",
    Blockquote: b"BLOCKQUOTE",
    Body: b"BODY",
    Button: b"BUTTON",
    Canvas: b"CANVAS",
    Caption: b"CAPTION",
    Cite: b"CITE",
    Code: b"CODE",
    Colgroup: b"COLGROUP",
    Data: b"DATA",
    Datalist: b"DATALIST",
    Dd: b"DD",
    Del: b"DEL",
    Details: b"DETAILS",
    Dfn: b"DFN",
    Dialog: b"DIALOG",
    Div: b"DIV",
    Dl: b"DL",
    Dt: b"DT",
    Em: b"EM",
    Fieldset: b"FIELDSET",
    Figcaption: b"FIGCAPTION",
    Figure: b"FIGURE",
    Footer: b"FOOTER",
    Form: b"FORM",
    H1: b"H1",
    H2: b"H2",
    H3: b"H3",
    H4: b"H4",
    H5: b"H5",
    H6: b"H6",
    Head: b"HEAD",
    Header: b"HEADER",
    Hgroup: b"HGROUP",
    Html: b"HTML",
    I: b"I",
    Iframe: b"IFRAME",
    Ins: b"INS",
    Kbd: b"KBD",
    Label: b"LABEL",
    Legend: b"LEGEND",
    Li: b"LI",
    Main: b"MAIN",
    Map: b"MAP",
    Mark: b"MARK",
    Math: b"MATH",
    Menu: b"MENU",
    Meter: b"METER",
    Nav: b"NAV",
    Noscript: b"NOSCRIPT",
    Object: b"OBJECT",
    Ol: b"OL",
    Optgroup: b"OPTGROUP",
    Option: b"OPTION",
    Output: b"OUTPUT",
    P: b"P",
    Picture: b"PICTURE",
    Pre: b"PRE",
    Progress: b"PROGRESS",
    Q: b"Q",
    Rb: b"RB",
    Rp: b"RP",
    Rt: b"RT",
    Rtc: b"RTC",
    Ruby: b"RUBY",
    S: b"S",
    Samp: b"SAMP",
    Script: b"SCRIPT",
    Section: b"SECTION",
    Select: b"SELECT",
    Slot: b"SLOT",
    Small: b"SMALL",
    Span: b"SPAN",
    Strong: b"STRONG",
    Style: b"STYLE",
    Sub: b"SUB",
    Summary: b"SUMMARY",
    Sup: b"SUP",
    Svg: b"SVG",
    Table: b"TABLE",
    Tbody: b"TBODY",
    Td: b"TD",
    Template: b"TEMPLATE",
    Textarea: b"TEXTAREA",
    Tfoot: b"TFOOT",
    Th: b"TH",
    Thead: b"THEAD",
    Time: b"TIME",
    Title: b"TITLE",
    Tr: b"TR",
    U: b"U",
    Ul: b"UL",
    Var: b"VAR",
    Video: b"VIDEO",

    Custom: b"CUSTOM",
    End,
}

const TAG_TYPES_NOT_ALLOWED_IN_PARAGRAPHS: [TagType; 26] = {
    use TagType::*;
    [
        Address, Article, Aside, Blockquote, Details, Div, Dl, Fieldset, Figcaption, Figure,
        Footer, Form, H1, H2, H3, H4, H5, H6, Header, Hr, Main, Nav, Ol, P, Pre, Section,
    ]
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tag<'a> {
    kind: TagType,
    custom_tag_name: &'a [u8],
}

impl Default for Tag<'_> {
    fn default() -> Self {
        Self {
            kind: TagType::End,
            custom_tag_name: &[],
        }
    }
}

impl<'a> Tag<'a> {
    fn for_name(name: &'a [u8]) -> Self {
        let kind = TagType::for_name(name);
        Self {
            kind,
            custom_tag_name: if kind == TagType::Custom { name } else { &[] },
        }
    }

    fn is_void(&self) -> bool {
        (self.kind as u8) < TagType::EndOfVoidTags as u8
    }

    fn can_contain(&self, other: &Self) -> bool {
        use TagType::*;
        let child = other.kind;
        match self.kind {
            Li => child != Li,
            Dt | Dd => child != Dt && child != Dd,
            P => !TAG_TYPES_NOT_ALLOWED_IN_PARAGRAPHS.contains(&child),
            Colgroup => child == Col,
            Rb | Rt | Rp => child != Rb && child != Rt && child != Rp,
            Optgroup => child != Optgroup,
            Tr => child != Tr,
            Td | Th => child != Td && child != Th && child != Tr,
            _ => true,
        }
    }
}

/// A stack of tags in serialization order. A four-byte count header in native
/// byte order precedes the tags. Each built-in tag takes one byte. A custom tag
/// stores its type, a length byte, and the full name. Only serialization
/// truncates long names.
///
/// A sparse index locates custom names on pop without adding an offset word
/// to each built-in tag. The scanner often restores an unchanged stack. With
/// the header in the same buffer, it can check for changes by comparing a
/// single byte slice.
#[derive(Debug, PartialEq, Eq)]
struct TagStack {
    bytes: Vec<u8>,
    custom: Vec<CustomTag>,
    depth: usize,
    // Names that require truncation or strncpy's NUL padding on serialization.
    noncanonical_names: usize,
    // Scans for names and implicit end tags repeatedly inspect the same parent.
    // Cache its type to avoid decoding the packed tail and custom index each
    // time. Push knows the type. Pop and restore refresh it after changing the
    // stack.
    top_kind: Option<TagType>,
}

impl Default for TagStack {
    fn default() -> Self {
        Self {
            bytes: vec![0; 4],
            custom: Vec::new(),
            depth: 0,
            noncanonical_names: 0,
            top_kind: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CustomTag {
    depth: usize,
    start: usize,
    end: usize,
    noncanonical: bool,
}

impl TagStack {
    fn len(&self) -> usize {
        self.depth
    }

    fn is_empty(&self) -> bool {
        self.depth == 0
    }

    fn clear(&mut self) {
        self.bytes.truncate(4);
        self.bytes[..4].fill(0);
        self.custom.clear();
        self.depth = 0;
        self.noncanonical_names = 0;
        self.top_kind = None;
    }

    fn refresh_header(&mut self) {
        // Both u16 counts describe the full live stack. Truncating serialization
        // overwrites the output's first count, never this live representation.
        // Repeating the u16 in a u32 gives the same two native-endian counts on
        // both little- and big-endian hosts.
        let count = self.depth.min(usize::from(u16::MAX)) as u32;
        self.bytes[..4].copy_from_slice(&(count | (count << 16)).to_ne_bytes());
    }

    fn refresh_top_kind(&mut self) {
        self.top_kind = if self.is_empty() {
            None
        } else if self
            .custom
            .last()
            .is_some_and(|tag| tag.depth + 1 == self.depth)
        {
            Some(TagType::Custom)
        } else {
            Some(TagType::from_byte(*self.bytes.last().unwrap()))
        };
    }

    fn last(&self) -> Option<Tag<'_>> {
        let kind = self.top_kind?;
        let custom_tag_name = if kind == TagType::Custom {
            &self.bytes[self.custom.last().unwrap().start + 2..]
        } else {
            &[]
        };
        Some(Tag {
            kind,
            custom_tag_name,
        })
    }

    fn last_matches_name(&self, name: &[u8]) -> bool {
        self.last().is_some_and(|tag| {
            if tag.kind == TagType::Custom {
                tag.custom_tag_name == name && TagType::for_name(name) == TagType::Custom
            } else {
                // Sentinels have no spelling, and cannot match the empty
                // custom name produced when an implicit scan reaches EOF.
                !name.is_empty() && tag.kind.name() == name
            }
        })
    }

    fn push(&mut self, tag: Tag<'_>) {
        if tag.kind == TagType::Custom {
            let name = tag.custom_tag_name;
            let start = self.bytes.len();
            let noncanonical = name.len() > usize::from(u8::MAX) || name.contains(&0);
            self.bytes.reserve(2 + name.len());
            self.bytes.push(tag.kind as u8);
            self.bytes.push(name.len().min(usize::from(u8::MAX)) as u8);
            self.bytes.extend_from_slice(name);
            self.custom.push(CustomTag {
                depth: self.depth,
                start,
                end: self.bytes.len(),
                noncanonical,
            });
            self.noncanonical_names += usize::from(noncanonical);
        } else {
            self.bytes.push(tag.kind as u8);
        }
        self.depth += 1;
        self.refresh_header();
        self.top_kind = Some(tag.kind);
    }

    fn pop(&mut self) {
        if self.depth == 0 {
            return;
        }
        self.depth -= 1;
        if self
            .custom
            .last()
            .is_some_and(|tag| tag.depth == self.depth)
        {
            let tag = self.custom.pop().unwrap();
            self.bytes.truncate(tag.start);
            self.noncanonical_names -= usize::from(tag.noncanonical);
        } else {
            self.bytes.pop();
        }
        self.refresh_top_kind();
        self.refresh_header();
    }

    fn iter(&self) -> impl Iterator<Item = Tag<'_>> {
        let mut custom = self.custom.iter();
        let mut offset = 4;
        (0..self.depth).map(move |_| {
            let kind = TagType::from_byte(self.bytes[offset]);
            offset += 1;
            let custom_tag_name = if kind == TagType::Custom {
                let end = custom.next().expect("custom tag has an index").end;
                let name = &self.bytes[offset + 1..end];
                offset = end;
                name
            } else {
                &[]
            };
            Tag {
                kind,
                custom_tag_name,
            }
        })
    }

    fn contains_kind(&self, kind: TagType) -> bool {
        // Search from the top, like C. Custom spelling bytes can equal a tag
        // discriminant, so only inspect the builtin runs between customs.
        let mut end = self.bytes.len();
        for custom in self.custom.iter().rev() {
            if self.bytes[custom.end..end]
                .iter()
                .rev()
                .any(|&byte| byte == kind as u8)
                || kind == TagType::Custom
            {
                return true;
            }
            end = custom.start;
        }
        self.bytes[4..end]
            .iter()
            .rev()
            .any(|&byte| byte == kind as u8)
    }

    fn matches(&self, buffer: &[u8]) -> bool {
        // A full snapshot already uses the live representation. Comparing it
        // directly avoids maintaining and invalidating a second cached copy.
        // Long names keep all their bytes in memory even when the length byte
        // is clamped. This isn't the serialized format. A long name's tail can
        // look like additional tags. To be safe, rebuild any state containing
        // a noncanonical name.
        if self.noncanonical_names != 0 || self.depth > usize::from(u16::MAX) {
            return false;
        }
        (buffer.is_empty() && self.is_empty()) || buffer == self.bytes
    }
}

#[cfg(test)]
impl<'a> FromIterator<Tag<'a>> for TagStack {
    fn from_iter<T: IntoIterator<Item = Tag<'a>>>(tags: T) -> Self {
        let mut stack = Self::default();
        for tag in tags {
            stack.push(tag);
        }
        stack
    }
}

// Character classes as in C's default locale, not Unicode's.
// iswspace includes vertical tab, unlike Rust's u8::is_ascii_whitespace.
fn is_space(c: i32) -> bool {
    matches!(c, 0x09..=0x0d | 0x20)
}

// Classification and ASCII uppercasing for tag names in the C locale.
const TAG_NAME_CHARS: [u8; 128] = {
    let mut chars = [0; 128];
    let mut c = 0;
    while c < chars.len() {
        chars[c] = match c {
            0x61..=0x7a => c as u8 - (b'a' - b'A'),
            0x30..=0x39 | 0x41..=0x5a | 0x2d | 0x3a => c as u8,
            _ => 0,
        };
        c += 1;
    }
    chars
};

fn to_upper(c: i32) -> i32 {
    if (i32::from(b'a')..=i32::from(b'z')).contains(&c) {
        c - i32::from(b'a' - b'A')
    } else {
        c
    }
}

// Almost all tag names fit on the stack. Use a local length and a fixed
// buffer in that case, rather than updating a Vec and checking its capacity
// for each character. The reusable Vec is needed only for long custom names.
fn scan_tag_name<'a>(
    lexer: &mut dyn Lexer,
    long_name: &'a mut Vec<u8>,
    short_name: &'a mut [u8; 16],
    mut c: i32,
) -> &'a [u8] {
    for i in 0..short_name.len() {
        let byte = TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0);
        if byte == 0 {
            return &short_name[..i];
        }
        short_name[i] = byte;
        lexer.advance(false);
        c = lexer.lookahead();
    }
    scan_long_tag_name(lexer, long_name, short_name, c)
}

#[inline(never)]
fn scan_long_tag_name<'a>(
    lexer: &mut dyn Lexer,
    tag_name: &'a mut Vec<u8>,
    prefix: &[u8],
    mut c: i32,
) -> &'a [u8] {
    tag_name.clear();
    tag_name.extend_from_slice(prefix);
    loop {
        let byte = TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0);
        if byte == 0 {
            return tag_name;
        }
        tag_name.push(byte);
        lexer.advance(false);
        c = lexer.lookahead();
    }
}

// A built-in closing name usually matches its parent. Compare as the lexer
// advances. Only a mismatched implicit close needs the full spelling.
fn scan_builtin_prefix(lexer: &mut dyn Lexer, expected: &[u8], mut c: i32) -> (usize, i32) {
    for (i, &byte) in expected.iter().enumerate() {
        let normalized = if byte.is_ascii_uppercase() {
            c & !0x20
        } else {
            c
        };
        if normalized != i32::from(byte) {
            return (i, c);
        }
        lexer.advance(false);
        c = lexer.lookahead();
    }
    (expected.len(), c)
}

#[inline(never)]
fn scan_name_after_prefix<'a>(
    lexer: &mut dyn Lexer,
    long_name: &'a mut Vec<u8>,
    short_name: &'a mut [u8; 16],
    prefix: &[u8],
    mut c: i32,
) -> &'a [u8] {
    short_name[..prefix.len()].copy_from_slice(prefix);
    for i in prefix.len()..short_name.len() {
        let byte = TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0);
        if byte == 0 {
            return &short_name[..i];
        }
        short_name[i] = byte;
        lexer.advance(false);
        c = lexer.lookahead();
    }
    scan_long_tag_name(lexer, long_name, short_name, c)
}

fn scan_comment(lexer: &mut dyn Lexer) -> bool {
    if lexer.lookahead() != i32::from(b'-') {
        return false;
    }
    lexer.advance(false);
    if lexer.lookahead() != i32::from(b'-') {
        return false;
    }
    lexer.advance(false);

    let mut dashes = 0u32;
    loop {
        match lexer.lookahead() {
            0 => return false,
            0x2d => dashes = dashes.wrapping_add(1),
            0x3e if dashes >= 2 => {
                lexer.set_result_symbol(COMMENT as u16);
                lexer.advance(false);
                lexer.mark_end();
                return true;
            }
            _ => dashes = 0,
        }
        lexer.advance(false);
    }
}

/// The scanner's tag stack. Owned vectors also implement C's free/destroy steps.
#[derive(Default)]
pub(crate) struct Scanner {
    tags: TagStack,
    long_tag_name: Vec<u8>,
}

impl Scanner {
    fn scan_raw_text(&self, lexer: &mut dyn Lexer) -> bool {
        let Some(parent) = self.tags.last() else {
            return false;
        };

        lexer.mark_end();
        let end_delimiter: &[u8] = if parent.kind == TagType::Script {
            b"</SCRIPT"
        } else {
            b"</STYLE"
        };

        let mut delimiter_index = 0;
        let mut c = lexer.lookahead();
        while c != 0 {
            if to_upper(c) == i32::from(end_delimiter[delimiter_index]) {
                delimiter_index += 1;
                if delimiter_index == end_delimiter.len() {
                    break;
                }
                lexer.advance(false);
                c = lexer.lookahead();
            } else {
                // Consume the mismatch, even when it is '<', rather than
                // reconsidering it as a new delimiter. Once reset, only '<'
                // can start another match. All intermediate mark_end calls
                // would be overwritten, so mark just the end of this run.
                delimiter_index = 0;
                loop {
                    lexer.advance(false);
                    c = lexer.lookahead();
                    if c == 0 || c == i32::from(b'<') {
                        break;
                    }
                }
                lexer.mark_end();
            }
        }

        lexer.set_result_symbol(RAW_TEXT as u16);
        true
    }

    fn scan_implicit_end_tag(&mut self, lexer: &mut dyn Lexer, c: i32) -> bool {
        if c == i32::from(b'/') {
            self.scan_implicit_closing_tag(lexer)
        } else {
            self.scan_implicit_opening_tag(lexer, c)
        }
    }

    // Matching builtin closes need neither a collected name nor a containment
    // check. Keep the recovery buffer and opening-tag work out of this frame.
    #[inline(never)]
    fn scan_implicit_closing_tag(&mut self, lexer: &mut dyn Lexer) -> bool {
        lexer.advance(false);
        let c = lexer.lookahead();
        let expected = self
            .tags
            .top_kind
            .filter(|&kind| kind != TagType::Custom)
            .map_or(&[][..], TagType::name);
        let (prefix, next) = scan_builtin_prefix(lexer, expected, c);
        if !expected.is_empty()
            && prefix == expected.len()
            && TAG_NAME_CHARS.get(next as usize).copied().unwrap_or(0) == 0
        {
            return false;
        }
        self.scan_implicit_close_recovery(lexer, &expected[..prefix], next)
    }

    #[inline(never)]
    fn scan_implicit_close_recovery(
        &mut self,
        lexer: &mut dyn Lexer,
        prefix: &[u8],
        c: i32,
    ) -> bool {
        let mut short_name = [0; 16];
        let name =
            scan_name_after_prefix(lexer, &mut self.long_tag_name, &mut short_name, prefix, c);
        if name.is_empty() && !lexer.eof() {
            return false;
        }
        if self.tags.last_matches_name(name) {
            return false;
        }
        let next_tag = Tag::for_name(name);
        // Recovery compares types, not custom spellings, and pops only one tag.
        if self.tags.contains_kind(next_tag.kind) {
            self.tags.pop();
            lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
            return true;
        }
        false
    }

    #[inline(never)]
    fn scan_implicit_opening_tag(&mut self, lexer: &mut dyn Lexer, c: i32) -> bool {
        if self.tags.last().is_some_and(|tag| tag.is_void()) {
            self.tags.pop();
            lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
            return true;
        }
        // Only exceptional parents in Tag::can_contain check the next tag's
        // type. For other parents, consume the complete name without collecting
        // or classifying it. Advance even on failure because the runtime
        // records the scan's furthest lookahead.
        if !matches!(
            self.tags.top_kind,
            Some(
                TagType::Li
                    | TagType::Dt
                    | TagType::Dd
                    | TagType::P
                    | TagType::Colgroup
                    | TagType::Rb
                    | TagType::Rt
                    | TagType::Rp
                    | TagType::Optgroup
                    | TagType::Tr
                    | TagType::Td
                    | TagType::Th
            )
        ) {
            let mut c = c;
            let mut byte = TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0);
            if byte == 0 && !lexer.eof() {
                return false;
            }
            while byte != 0 {
                lexer.advance(false);
                c = lexer.lookahead();
                byte = TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0);
            }
            // C also closes these three document-level tags at EOF, even
            // after a nonempty name. NUL lookahead alone does not imply EOF.
            if matches!(
                self.tags.top_kind,
                Some(TagType::Html | TagType::Head | TagType::Body)
            ) && lexer.eof()
            {
                self.tags.pop();
                lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
                return true;
            }
            return false;
        }
        let mut short_name = [0; 16];
        let name = scan_tag_name(lexer, &mut self.long_tag_name, &mut short_name, c);
        if name.is_empty() && !lexer.eof() {
            return false;
        }
        if self.tags.last().is_some_and(|parent| {
            !parent.can_contain(&Tag::for_name(name))
                || (matches!(parent.kind, TagType::Html | TagType::Head | TagType::Body)
                    && lexer.eof())
        }) {
            self.tags.pop();
            lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
            return true;
        }
        false
    }

    fn scan_start_tag_name(&mut self, lexer: &mut dyn Lexer, c: i32) -> bool {
        let mut short_name = [0; 16];
        let name = scan_tag_name(lexer, &mut self.long_tag_name, &mut short_name, c);
        if name.is_empty() {
            return false;
        }

        let tag = Tag::for_name(name);
        let kind = tag.kind;
        self.tags.push(tag);
        lexer.set_result_symbol(match kind {
            TagType::Script => SCRIPT_START_TAG_NAME as u16,
            TagType::Style => STYLE_START_TAG_NAME as u16,
            _ => START_TAG_NAME as u16,
        });
        true
    }

    fn scan_end_tag_name(&mut self, lexer: &mut dyn Lexer, c: i32) -> bool {
        let expected = self
            .tags
            .last()
            .filter(|tag| tag.kind != TagType::Custom)
            .map_or(&[][..], |tag| tag.kind.name());
        if !expected.is_empty() {
            let (prefix, mut next) = scan_builtin_prefix(lexer, expected, c);
            let mut byte = TAG_NAME_CHARS.get(next as usize).copied().unwrap_or(0);
            if prefix == 0 && byte == 0 {
                return false;
            }
            let matched = prefix == expected.len() && byte == 0;
            while byte != 0 {
                lexer.advance(false);
                next = lexer.lookahead();
                byte = TAG_NAME_CHARS.get(next as usize).copied().unwrap_or(0);
            }
            if matched {
                self.tags.pop();
                lexer.set_result_symbol(END_TAG_NAME as u16);
            } else {
                lexer.set_result_symbol(ERRONEOUS_END_TAG_NAME as u16);
            }
            return true;
        }

        let mut short_name = [0; 16];
        let name = scan_tag_name(lexer, &mut self.long_tag_name, &mut short_name, c);
        if name.is_empty() {
            return false;
        }

        if self.tags.last_matches_name(name) {
            self.tags.pop();
            lexer.set_result_symbol(END_TAG_NAME as u16);
        } else {
            lexer.set_result_symbol(ERRONEOUS_END_TAG_NAME as u16);
        }
        true
    }

    fn scan_self_closing_tag_delimiter(&mut self, lexer: &mut dyn Lexer) -> bool {
        lexer.advance(false);
        if lexer.lookahead() == i32::from(b'>') {
            lexer.advance(false);
            if !self.tags.is_empty() {
                self.tags.pop();
                lexer.set_result_symbol(SELF_CLOSING_TAG_DELIMITER as u16);
            }
            // C succeeds without setting the result when the tag stack is empty.
            return true;
        }
        false
    }
}

impl ExternalScanner for Scanner {
    fn scan(&mut self, lexer: &mut dyn Lexer, valid_symbols: &[bool]) -> bool {
        let valid_symbols = valid_symbols
            .first_chunk::<9>()
            .expect("HTML external symbols");
        if valid_symbols[RAW_TEXT] && !valid_symbols[START_TAG_NAME] && !valid_symbols[END_TAG_NAME]
        {
            return self.scan_raw_text(lexer);
        }

        let mut c = lexer.lookahead();
        while is_space(c) {
            lexer.advance(true);
            c = lexer.lookahead();
        }

        match c {
            0x3c => {
                lexer.mark_end();
                lexer.advance(false);
                c = lexer.lookahead();
                if c == i32::from(b'!') {
                    lexer.advance(false);
                    return scan_comment(lexer);
                }
                if valid_symbols[IMPLICIT_END_TAG] {
                    return self.scan_implicit_end_tag(lexer, c);
                }
            }
            0 => {
                if valid_symbols[IMPLICIT_END_TAG] {
                    return self.scan_implicit_end_tag(lexer, c);
                }
            }
            0x2f => {
                if valid_symbols[SELF_CLOSING_TAG_DELIMITER] {
                    return self.scan_self_closing_tag_delimiter(lexer);
                }
            }
            _ => {
                if (valid_symbols[START_TAG_NAME] || valid_symbols[END_TAG_NAME])
                    && !valid_symbols[RAW_TEXT]
                {
                    return if valid_symbols[START_TAG_NAME] {
                        self.scan_start_tag_name(lexer, c)
                    } else {
                        self.scan_end_tag_name(lexer, c)
                    };
                }
            }
        }
        false
    }

    fn serialize(&mut self, buffer: &mut [u8]) -> usize {
        // The full native-endian header is maintained alongside the entries.
        // Canonical snapshots can be copied without separately writing counts.
        // Each entry takes at least one byte, so fitting implies a u16 depth.
        // C always leaves the last byte of the serialization buffer unused.
        if self.tags.noncanonical_names == 0 && self.tags.bytes.len() < SERIALIZATION_BUFFER_SIZE {
            let size = self.tags.bytes.len();
            buffer[..size].copy_from_slice(&self.tags.bytes);
            return size;
        }
        let tag_count = self.tags.len().min(usize::from(u16::MAX)) as u16;
        let mut serialized_tag_count = 0u16;
        buffer[2..4].copy_from_slice(&tag_count.to_ne_bytes());
        let mut size = 4;

        if self.tags.custom.is_empty() {
            let count = usize::from(tag_count).min(SERIALIZATION_BUFFER_SIZE - 5);
            buffer[4..4 + count].copy_from_slice(&self.tags.bytes[4..4 + count]);
            buffer[..2].copy_from_slice(&(count as u16).to_ne_bytes());
            return 4 + count;
        }

        for tag in self.tags.iter().take(usize::from(tag_count)) {
            if tag.kind == TagType::Custom {
                let name_length = tag.custom_tag_name.len().min(usize::from(u8::MAX));
                if size + 2 + name_length >= SERIALIZATION_BUFFER_SIZE {
                    break;
                }
                buffer[size] = tag.kind as u8;
                buffer[size + 1] = name_length as u8;
                size += 2;

                // Match strncpy's zero padding, including names restored by
                // deserialize that contain an embedded NUL.
                let name = &tag.custom_tag_name[..name_length];
                let copy_length = name.iter().position(|&c| c == 0).unwrap_or(name_length);
                buffer[size..size + copy_length].copy_from_slice(&name[..copy_length]);
                buffer[size + copy_length..size + name_length].fill(0);
                size += name_length;
            } else {
                if size + 1 >= SERIALIZATION_BUFFER_SIZE {
                    break;
                }
                buffer[size] = tag.kind as u8;
                size += 1;
            }
            serialized_tag_count += 1;
        }
        buffer[..2].copy_from_slice(&serialized_tag_count.to_ne_bytes());
        size
    }

    fn deserialize(&mut self, buffer: &[u8]) {
        if !self.tags.matches(buffer) {
            self.restore(buffer);
        }
    }
}

impl Scanner {
    // Keep the rebuilding path's register/stack setup out of identical restores.
    #[inline(never)]
    fn restore(&mut self, buffer: &[u8]) {
        self.tags.clear();
        if buffer.is_empty() {
            return;
        }

        let serialized_tag_count = usize::from(u16::from_ne_bytes([buffer[0], buffer[1]]));
        let tag_count = usize::from(u16::from_ne_bytes([buffer[2], buffer[3]]));
        if tag_count == 0 {
            return;
        }
        self.tags.bytes.extend_from_slice(&buffer[4..]);
        if buffer.len() != 4 + serialized_tag_count {
            let mut offset = 4;
            for depth in 0..serialized_tag_count {
                if self.tags.bytes[offset] == TagType::Custom as u8 {
                    let start = offset;
                    let end = offset + 2 + usize::from(self.tags.bytes[offset + 1]);
                    let noncanonical = self.tags.bytes[offset + 2..end].contains(&0);
                    self.tags.custom.push(CustomTag {
                        depth,
                        start,
                        end,
                        noncanonical,
                    });
                    self.tags.noncanonical_names += usize::from(noncanonical);
                    offset = end;
                } else {
                    offset += 1;
                }
            }
        }
        // The stack depth survives buffer exhaustion. Missing entries are
        // END_ tags (tag_new), not zero-valued AREA tags.
        self.tags.bytes.resize(
            self.tags.bytes.len() + tag_count - serialized_tag_count,
            TagType::End as u8,
        );
        self.tags.depth = tag_count;
        self.tags.refresh_header();
        self.tags.refresh_top_kind();
    }
}

/// Creates a scanner (C's `tree_sitter_html_external_scanner_create`).
pub(crate) fn create() -> Box<dyn ExternalScanner> {
    Box::<Scanner>::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Call {
        Advance(usize, bool),
        MarkEnd(usize),
        Result(u16),
        Eof(usize),
    }

    struct TestLexer {
        input: Vec<i32>,
        position: usize,
        end: Option<usize>,
        symbol: u16,
        calls: RefCell<Vec<Call>>,
    }

    impl TestLexer {
        fn new(input: &str) -> Self {
            Self {
                input: input.chars().map(|c| c as i32).collect(),
                position: 0,
                end: None,
                symbol: u16::MAX,
                calls: RefCell::default(),
            }
        }
    }

    impl Lexer for TestLexer {
        fn lookahead(&self) -> i32 {
            self.input.get(self.position).copied().unwrap_or(0)
        }

        fn result_symbol(&self) -> u16 {
            self.symbol
        }

        fn set_result_symbol(&mut self, symbol: u16) {
            self.symbol = symbol;
            self.calls.borrow_mut().push(Call::Result(symbol));
        }

        fn advance(&mut self, skip: bool) {
            self.calls
                .borrow_mut()
                .push(Call::Advance(self.position, skip));
            if self.position < self.input.len() {
                self.position += 1;
            }
        }

        fn mark_end(&mut self) {
            self.end = Some(self.position);
            self.calls.borrow_mut().push(Call::MarkEnd(self.position));
        }

        fn eof(&self) -> bool {
            self.calls.borrow_mut().push(Call::Eof(self.position));
            self.position == self.input.len()
        }

        fn get_column(&mut self) -> u32 {
            panic!("the HTML scanner does not call get_column")
        }

        fn is_at_included_range_start(&self) -> bool {
            panic!("the HTML scanner does not check included ranges")
        }
    }

    fn scan(scanner: &mut Scanner, input: &str, symbols: &[usize]) -> (bool, TestLexer) {
        let mut lexer = TestLexer::new(input);
        let mut valid = [false; 9];
        for &symbol in symbols {
            valid[symbol] = true;
        }
        let accepted = scanner.scan(&mut lexer, &valid);
        (accepted, lexer)
    }

    fn with_tags(names: &[&str]) -> Scanner {
        Scanner {
            tags: names
                .iter()
                .map(|name| Tag::for_name(name.as_bytes()))
                .collect(),
            ..Scanner::default()
        }
    }

    fn serialized(scanner: &mut dyn ExternalScanner) -> Vec<u8> {
        let mut buffer = [0xa5; SERIALIZATION_BUFFER_SIZE];
        let size = scanner.serialize(&mut buffer);
        assert!(buffer[size..].iter().all(|&byte| byte == 0xa5));
        buffer[..size].to_vec()
    }

    fn header(serialized_count: u16, total_count: u16) -> Vec<u8> {
        [serialized_count.to_ne_bytes(), total_count.to_ne_bytes()].concat()
    }

    #[test]
    fn tag_map_and_serialized_discriminants() {
        assert_eq!(TAG_TYPES_BY_TAG_NAME.len(), 126);
        for (i, &(name, kind)) in TAG_TYPES_BY_TAG_NAME.iter().enumerate() {
            let id = if i < 23 { i } else { i + 1 } as u8;
            assert_eq!(kind as u8, id);
            assert_eq!(TagType::from_byte(id), kind);
            let tag = Tag::for_name(name);
            assert_eq!(tag.kind, kind);
            assert_eq!(tag.is_void(), i < 23);
            if kind == TagType::Custom {
                assert_eq!(tag.custom_tag_name, b"CUSTOM");
            } else {
                assert!(tag.custom_tag_name.is_empty());
            }
        }
        assert_eq!(Tag::default().kind as u8, 127);
        for name in [b"".as_slice(), b"END_", b"div", b"DIV\0", b"X-A"] {
            assert_eq!(Tag::for_name(name).kind, TagType::Custom);
        }
    }

    #[test]
    fn parent_name_comparison_matches_tag_classification() {
        let mut parents: Vec<_> = TAG_TYPES_BY_TAG_NAME
            .iter()
            .map(|&(name, _)| Tag::for_name(name))
            .collect();
        parents.extend([
            Tag::default(),
            Tag {
                kind: TagType::EndOfVoidTags,
                custom_tag_name: &[],
            },
            Tag::for_name(b""),
            Tag::for_name(b"X-A"),
            Tag::for_name(b"DIV\0"),
            // Snapshots can restore a custom tag whose bytes spell a builtin.
            // The C comparison still requires the tag types to match.
            Tag {
                kind: TagType::Custom,
                custom_tag_name: b"DIV",
            },
        ]);
        let mut names: Vec<_> = TAG_TYPES_BY_TAG_NAME
            .iter()
            .map(|&(name, _)| name)
            .collect();
        names.extend([b"".as_slice(), b"X-A", b"X-B", b"DIV\0", b"div", b"END_"]);
        for parent in parents {
            let stack = TagStack::from_iter([parent]);
            for &name in &names {
                assert_eq!(
                    stack.last_matches_name(name),
                    parent == Tag::for_name(name),
                    "parent={parent:?}, name={name:?}",
                );
            }
        }
        for name in names {
            assert!(!TagStack::default().last_matches_name(name));
        }
    }

    #[test]
    fn serialization_layout_and_reset() {
        let mut scanner = with_tags(&["HTML", "SCRIPT", "X-A"]);
        let mut expected = header(3, 3);
        expected.extend_from_slice(&[66, 99, 126, 3, b'X', b'-', b'A']);
        assert_eq!(serialized(&mut scanner), expected);

        let mut restored = with_tags(&["OLD"]);
        restored.deserialize(&expected);
        assert_eq!(restored.tags, scanner.tags);
        assert_eq!(serialized(&mut restored), expected);
        restored.deserialize(&[]);
        assert!(restored.tags.is_empty());
        assert_eq!(serialized(&mut restored), header(0, 0));
        assert_eq!(serialized(create().as_mut()), header(0, 0));
    }

    #[test]
    fn serialization_limits_preserve_depth_with_end_sentinels() {
        let mut scanner = Scanner {
            tags: std::iter::repeat_n(Tag::for_name(b"DIV"), usize::from(u16::MAX) + 1).collect(),
            ..Scanner::default()
        };
        let bytes = serialized(&mut scanner);
        assert_eq!(bytes.len(), 1023);
        assert_eq!(bytes[..4], header(1019, u16::MAX));
        assert!(bytes[4..].iter().all(|&byte| byte == 48));
        assert_eq!(scanner.tags.len(), usize::from(u16::MAX) + 1);

        let mut restored = Scanner::default();
        restored.deserialize(&bytes);
        assert_eq!(restored.tags.len(), usize::from(u16::MAX));
        assert_eq!(restored.tags.bytes[4..1023], scanner.tags.bytes[4..1023]);
        assert!(
            restored
                .tags
                .iter()
                .skip(1019)
                .all(|tag| tag == Tag::default())
        );
        assert_eq!(serialized(&mut restored), bytes);
    }

    #[test]
    fn packed_header_tracks_count_boundaries_and_backtracking() {
        let mut scanner = Scanner::default();
        let mut snapshots = Vec::new();
        for depth in 0..=300 {
            let expected = header(depth, depth);
            assert_eq!(&scanner.tags.bytes[..4], expected);
            let snapshot = serialized(&mut scanner);
            assert!(scanner.tags.matches(&snapshot));
            // Header-only changes must defeat the unchanged-restore shortcut.
            for index in 0..4 {
                let mut altered = snapshot.clone();
                altered[index] ^= 1;
                assert!(!scanner.tags.matches(&altered));
            }
            if matches!(depth, 0 | 1 | 254 | 255 | 256 | 257 | 300) {
                snapshots.push(snapshot);
            }
            scanner.tags.push(Tag::for_name(b"DIV"));
        }
        for depth in (0..=300).rev() {
            scanner.tags.pop();
            assert_eq!(&scanner.tags.bytes[..4], header(depth, depth));
        }
        for snapshot in snapshots.iter().rev().chain(&snapshots) {
            scanner.deserialize(snapshot);
            assert!(scanner.tags.matches(snapshot));
            assert_eq!(&serialized(&mut scanner), snapshot);
        }
        scanner.deserialize(&[]);
        assert_eq!(scanner.tags.bytes, [0; 4]);
    }

    #[test]
    fn clamped_live_header_cannot_short_circuit_a_restore() {
        let mut tags: TagStack =
            std::iter::repeat_n(Tag::for_name(b"DIV"), usize::from(u16::MAX)).collect();
        assert_eq!(&tags.bytes[..4], header(u16::MAX, u16::MAX));
        assert!(tags.matches(&tags.bytes));
        tags.push(Tag::for_name(b"P"));
        assert_eq!(&tags.bytes[..4], header(u16::MAX, u16::MAX));
        // Like a clamped custom-name length, clamped counts are not a canonical
        // live representation, even if all the bytes themselves match.
        assert!(!tags.matches(&tags.bytes));
        tags.pop();
        assert!(tags.matches(&tags.bytes));
    }

    #[test]
    fn custom_name_truncation_and_strict_buffer_boundary() {
        for (builtin_count, fits) in [(762, true), (763, false)] {
            let mut scanner = Scanner {
                tags: std::iter::repeat_n(Tag::for_name(b"DIV"), builtin_count).collect(),
                ..Scanner::default()
            };
            scanner.tags.push(Tag::for_name(&[b'X'; 300]));
            let bytes = serialized(&mut scanner);
            let expected_count = builtin_count + usize::from(fits);
            assert_eq!(
                bytes[..4],
                header(expected_count as u16, (builtin_count + 1) as u16)
            );
            let mut restored = Scanner::default();
            restored.deserialize(&bytes);
            let last = restored.tags.last().unwrap();
            if fits {
                assert_eq!(bytes.len(), 1023);
                assert_eq!(&bytes[766..768], &[126, 255]);
                assert_eq!(last.custom_tag_name, vec![b'X'; 255]);
            } else {
                assert_eq!(bytes.len(), 767);
                assert_eq!(last, Tag::default());
            }
        }
    }

    #[test]
    fn serialization_uses_strncpy_not_memcpy_for_custom_names() {
        let mut bytes = header(1, 1);
        bytes.extend_from_slice(&[126, 4, b'X', 0, b'Y', b'Z']);
        let mut scanner = Scanner::default();
        scanner.deserialize(&bytes);
        assert_eq!(scanner.tags.last().unwrap().custom_tag_name, b"X\0YZ");
        assert_eq!(&serialized(&mut scanner)[4..], &[126, 4, b'X', 0, 0, 0]);
    }

    #[test]
    fn packed_names_preserve_stack_order_across_pops_and_restores() {
        let mut bytes = header(7, 7);
        bytes.extend_from_slice(&[
            TagType::Div as u8,
            TagType::Custom as u8,
            3,
            b'X',
            b'-',
            b'A',
            TagType::P as u8,
            TagType::Custom as u8,
            0,
            TagType::Custom as u8,
            3,
            b'X',
            b'-',
            b'B',
            TagType::Script as u8,
            TagType::Html as u8,
        ]);
        let expected = [
            Tag::for_name(b"DIV"),
            Tag::for_name(b"X-A"),
            Tag::for_name(b"P"),
            Tag::for_name(b""),
            Tag::for_name(b"X-B"),
            Tag::for_name(b"SCRIPT"),
            Tag::for_name(b"HTML"),
        ];
        let mut scanner = Scanner::default();
        scanner.deserialize(&bytes);
        assert_eq!(serialized(&mut scanner), bytes);
        assert_eq!(scanner.tags.iter().collect::<Vec<_>>(), expected);
        let capacities = (
            scanner.tags.bytes.capacity(),
            scanner.tags.custom.capacity(),
        );
        for _ in 0..3 {
            for remaining in (0..expected.len()).rev() {
                assert_eq!(scanner.tags.last(), Some(expected[remaining]));
                scanner.tags.pop();
                assert_eq!(
                    scanner.tags.iter().collect::<Vec<_>>(),
                    expected[..remaining]
                );
            }
            assert!(scanner.tags.custom.is_empty());
            scanner.deserialize(&bytes);
            assert_eq!(serialized(&mut scanner), bytes);
            assert_eq!(
                (
                    scanner.tags.bytes.capacity(),
                    scanner.tags.custom.capacity(),
                ),
                capacities,
            );
        }

        // Replacing custom tags with a builtin-only snapshot must clear the
        // custom index too, including when the depth is filled with END_ tags.
        let mut truncated = header(1, 3);
        truncated.push(TagType::Div as u8);
        scanner.deserialize(&truncated);
        assert!(scanner.tags.custom.is_empty());
        assert_eq!(
            scanner.tags.iter().collect::<Vec<_>>(),
            [Tag::for_name(b"DIV"), Tag::default(), Tag::default()],
        );
        scanner.deserialize(&bytes);
        assert_eq!(serialized(&mut scanner), bytes);
        scanner.deserialize(&[]);
        assert_eq!(scanner.tags, TagStack::default());
    }

    // The C serializer's entry-at-a-time algorithm, independent of the packed
    // representation and its bulk-copy fast path.
    fn reference_serialized(tags: &[Tag<'_>]) -> Vec<u8> {
        let count = tags.len().min(usize::from(u16::MAX));
        let mut bytes = header(0, count as u16);
        let mut written = 0u16;
        for tag in tags.iter().take(count) {
            if tag.kind == TagType::Custom {
                let name = &tag.custom_tag_name[..tag.custom_tag_name.len().min(255)];
                if bytes.len() + 2 + name.len() >= SERIALIZATION_BUFFER_SIZE {
                    break;
                }
                bytes.extend_from_slice(&[tag.kind as u8, name.len() as u8]);
                let mut terminated = false;
                for &byte in name {
                    terminated |= byte == 0;
                    bytes.push(if terminated { 0 } else { byte });
                }
            } else {
                if bytes.len() + 1 >= SERIALIZATION_BUFFER_SIZE {
                    break;
                }
                bytes.push(tag.kind as u8);
            }
            written += 1;
        }
        bytes[..2].copy_from_slice(&written.to_ne_bytes());
        bytes
    }

    #[test]
    fn packed_mutations_match_entrywise_serialization() {
        let long_name = [b'X'; 300];
        let boundary_name = [b'Y'; 255];
        let choices = [
            Tag::for_name(b"DIV"),
            Tag::for_name(b"X-ONE"),
            Tag::for_name(b""),
            Tag::for_name(&long_name),
            Tag::for_name(&boundary_name),
            Tag::for_name(b"X\0YZ"),
            Tag::for_name(b"SPAN"),
            Tag::default(),
            Tag {
                kind: TagType::Custom,
                custom_tag_name: b"DIV",
            },
        ];
        let mut scanner = Scanner::default();
        let mut expected = Vec::new();
        let mut random = 1u32;
        for _ in 0..1000 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            if random.is_multiple_of(4) && !expected.is_empty() {
                expected.pop();
                scanner.tags.pop();
            } else {
                let tag = choices[random as usize % choices.len()];
                expected.push(tag);
                scanner.tags.push(tag);
            }
            assert_eq!(scanner.tags.iter().collect::<Vec<_>>(), expected);
            assert_eq!(scanner.tags.last(), expected.last().copied());
            assert_eq!(serialized(&mut scanner), reference_serialized(&expected));
        }
        while !expected.is_empty() {
            scanner.tags.pop();
            expected.pop();
            assert_eq!(scanner.tags.iter().collect::<Vec<_>>(), expected);
            assert_eq!(serialized(&mut scanner), reference_serialized(&expected));
        }
        assert_eq!(scanner.tags, TagStack::default());
    }

    #[test]
    fn recovery_search_skips_custom_spelling_and_length_bytes() {
        // Every builtin discriminant occurs inside this restored custom name.
        let name: Vec<u8> = (0..=TagType::End as u8).collect();
        let mut expected = vec![
            Tag::for_name(b"DIV"),
            Tag::for_name(&name),
            Tag::for_name(b"P"),
            Tag::for_name(b""),
            Tag::for_name(b"SCRIPT"),
        ];
        let mut tags: TagStack = expected.iter().copied().collect();
        loop {
            for byte in 0..=TagType::End as u8 {
                let kind = TagType::from_byte(byte);
                assert_eq!(
                    tags.contains_kind(kind),
                    expected.iter().any(|tag| tag.kind == kind)
                );
            }
            if expected.pop().is_none() {
                break;
            }
            tags.pop();
        }
    }

    #[test]
    fn popping_lossy_names_reenables_bulk_serialization() {
        let long_name = [b'X'; 300];
        let mut scanner = Scanner::default();
        let mut tags = Vec::new();
        for tag in [
            Tag::for_name(b"DIV"),
            Tag::for_name(&long_name),
            Tag::for_name(b"P"),
            Tag::for_name(b"X\0YZ"),
            Tag::for_name(b"SPAN"),
        ] {
            tags.push(tag);
            scanner.tags.push(tag);
            assert_eq!(serialized(&mut scanner), reference_serialized(&tags));
        }
        for expected_noncanonical in [2, 1, 1, 0, 0] {
            scanner.tags.pop();
            tags.pop();
            assert_eq!(scanner.tags.noncanonical_names, expected_noncanonical);
            let bytes = serialized(&mut scanner);
            assert_eq!(bytes, reference_serialized(&tags));
            if expected_noncanonical == 0 {
                assert_eq!(bytes, scanner.tags.bytes);
            }
        }
    }

    #[test]
    fn long_live_names_cannot_alias_a_different_wire_stack() {
        let mut long_name = [b'X'; 300];
        // The end of this name in memory looks like a second CUSTOM header.
        // Reading only the first 255 bytes of the name (its clamped length)
        // could make that header and the next built-in tag look like a custom
        // name of length 44.
        long_name[255] = TagType::Custom as u8;
        long_name[256] = 44;
        let mut scanner = Scanner::default();
        scanner.tags.push(Tag::for_name(&long_name));
        scanner.tags.push(Tag::for_name(b"P"));
        let mut snapshot = header(2, 2);
        snapshot.extend_from_slice(&scanner.tags.bytes[4..]);
        assert!(!scanner.tags.matches(&snapshot));
        scanner.deserialize(&snapshot);
        let tags: Vec<_> = scanner.tags.iter().collect();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].custom_tag_name, [b'X'; 255]);
        assert_eq!(tags[1].kind, TagType::Custom);
        assert_eq!(tags[1].custom_tag_name.len(), 44);
        assert_eq!(tags[1].custom_tag_name.last(), Some(&(TagType::P as u8)));
        assert_eq!(serialized(&mut scanner), snapshot);
    }

    #[test]
    fn packed_state_matches_mutations_and_backtracking() {
        let mut scanner = with_tags(&["HTML", "DIV", "X-ONE"]);
        let original = serialized(&mut scanner);
        assert!(scanner.tags.matches(&original));
        assert_eq!(scanner.tags.noncanonical_names, 0);
        for _ in 0..3 {
            scanner.deserialize(&original);
            assert!(scanner.tags.matches(&original));
            assert!(!scan(&mut scanner, "</x-one>", &[IMPLICIT_END_TAG]).0);
            assert_eq!(serialized(&mut scanner), original);
        }

        assert!(scan(&mut scanner, "span>", &[START_TAG_NAME]).0);
        assert!(!scanner.tags.matches(&original));
        let deeper = serialized(&mut scanner);
        assert!(scanner.tags.matches(&deeper));
        assert_ne!(deeper, original);
        assert!(scan(&mut scanner, "span>", &[END_TAG_NAME]).0);
        assert!(scanner.tags.matches(&original));
        assert!(!scanner.tags.matches(&deeper));
        scanner.deserialize(&deeper);
        assert_eq!(scanner.tags.last(), Some(Tag::for_name(b"SPAN")));
        assert_eq!(serialized(&mut scanner), deeper);
        scanner.deserialize(&original);
        assert_eq!(scanner.tags.last(), Some(Tag::for_name(b"X-ONE")));
        assert_eq!(serialized(&mut scanner), original);

        // Equal-sized snapshots can differ in either a builtin or a name byte.
        let mut other = original.clone();
        other[5] = TagType::P as u8;
        *other.last_mut().unwrap() = b'X';
        scanner.deserialize(&other);
        assert_eq!(scanner.tags, with_tags(&["HTML", "P", "X-ONX"]).tags);
        assert_eq!(serialized(&mut scanner), other);
        scanner.deserialize(&original);
        assert_eq!(scanner.tags, with_tags(&["HTML", "DIV", "X-ONE"]).tags);
        scanner.deserialize(&[]);
        assert!(scanner.tags.is_empty());
        assert_eq!(serialized(&mut scanner), header(0, 0));
    }

    #[test]
    fn packed_state_does_not_skip_lossy_restores_or_canonicalization() {
        let long_name = [b'X'; 300];
        let mut scanner = Scanner::default();
        scanner.tags.push(Tag::for_name(&long_name));
        let truncated_name = serialized(&mut scanner);
        assert!(!scanner.tags.matches(&truncated_name));
        assert_eq!(scanner.tags.last().unwrap().custom_tag_name.len(), 300);
        scanner.deserialize(&truncated_name);
        assert_eq!(scanner.tags.last().unwrap().custom_tag_name.len(), 255);
        assert_eq!(serialized(&mut scanner), truncated_name);
        assert_eq!(scanner.tags.noncanonical_names, 0);

        // The original last tag cannot fit, but its restored END_ sentinel can.
        scanner.tags = std::iter::repeat_n(Tag::for_name(b"DIV"), 763).collect();
        scanner.tags.push(Tag::for_name(&long_name));
        let truncated_stack = serialized(&mut scanner);
        scanner.deserialize(&truncated_stack);
        assert!(!scanner.tags.matches(&truncated_stack));
        let canonical = serialized(&mut scanner);
        assert_eq!(canonical[..4], header(764, 764));
        assert_eq!(canonical.last(), Some(&(TagType::End as u8)));
        assert_ne!(canonical, truncated_stack);
        assert_eq!(serialized(&mut scanner), canonical);

        let mut embedded_nul = header(1, 1);
        embedded_nul.extend_from_slice(&[126, 4, b'X', 0, b'Y', b'Z']);
        scanner.deserialize(&embedded_nul);
        assert!(!scanner.tags.matches(&embedded_nul));
        for _ in 0..2 {
            assert_eq!(&serialized(&mut scanner)[4..], &[126, 4, b'X', 0, 0, 0]);
            assert_eq!(scanner.tags.last().unwrap().custom_tag_name, b"X\0YZ");
            scanner.deserialize(&embedded_nul);
        }
    }

    #[test]
    fn scanner_dispatch_preserves_c_callbacks_for_all_symbol_masks() {
        // C's separate whitespace loop and character switch. Keep this model
        // independent of future fast-path dispatch or symbol-mask changes.
        fn reference(scanner: &mut Scanner, lexer: &mut TestLexer, valid: &[bool; 9]) -> bool {
            if valid[RAW_TEXT] && !valid[START_TAG_NAME] && !valid[END_TAG_NAME] {
                return scanner.scan_raw_text(lexer);
            }
            let mut c = lexer.lookahead();
            while matches!(c, 0x09..=0x0d | 0x20) {
                lexer.advance(true);
                c = lexer.lookahead();
            }
            match c {
                0x3c => {
                    lexer.mark_end();
                    lexer.advance(false);
                    c = lexer.lookahead();
                    if c == i32::from(b'!') {
                        lexer.advance(false);
                        return scan_comment(lexer);
                    }
                    if valid[IMPLICIT_END_TAG] {
                        return scanner.scan_implicit_end_tag(lexer, c);
                    }
                }
                0 if valid[IMPLICIT_END_TAG] => {
                    return scanner.scan_implicit_end_tag(lexer, c);
                }
                0x2f if valid[SELF_CLOSING_TAG_DELIMITER] => {
                    return scanner.scan_self_closing_tag_delimiter(lexer);
                }
                0 | 0x2f => {}
                _ if (valid[START_TAG_NAME] || valid[END_TAG_NAME]) && !valid[RAW_TEXT] => {
                    return if valid[START_TAG_NAME] {
                        scanner.scan_start_tag_name(lexer, c)
                    } else {
                        scanner.scan_end_tag_name(lexer, c)
                    };
                }
                _ => {}
            }
            false
        }

        for parent in [
            None,
            Some("DIV"),
            Some("BR"),
            Some("P"),
            Some("SCRIPT"),
            Some("X-A"),
        ] {
            for mask in 0..512 {
                let valid = std::array::from_fn(|i| mask & (1 << i) != 0);
                for prefix in ["", " \t\n\x0b\x0c\r"] {
                    for input in [
                        "", "\0more", "div>", "x-a>", "1>", "</DIV>", "<div>", "<p>", "<!--x-->",
                        "<!--x", "<!x", "/>", "/x", "<", "_", "@", "?", ">", "é", "\u{2003}",
                    ] {
                        let input = format!("{prefix}{input}");
                        let make_scanner =
                            || parent.map_or_else(Scanner::default, |p| with_tags(&[p]));
                        let mut expected = make_scanner();
                        let mut reference_lexer = TestLexer::new(&input);
                        let accepted = reference(&mut expected, &mut reference_lexer, &valid);
                        let mut actual = make_scanner();
                        let mut lexer = TestLexer::new(&input);
                        assert_eq!(
                            actual.scan(&mut lexer, &valid),
                            accepted,
                            "{parent:?}: {input:?}, {mask}"
                        );
                        assert_eq!(actual.tags, expected.tags);
                        assert_eq!(lexer.position, reference_lexer.position);
                        assert_eq!(lexer.end, reference_lexer.end);
                        assert_eq!(lexer.symbol, reference_lexer.symbol);
                        assert_eq!(
                            lexer.calls, reference_lexer.calls,
                            "{parent:?}: {input:?}, {mask}"
                        );
                        assert_eq!(serialized(&mut actual), serialized(&mut expected));
                    }
                }
            }
        }
    }

    #[test]
    fn shallow_snapshot_equality_checks_every_byte_and_backtracking() {
        let mut scanner = Scanner::default();
        for depth in (0..65).chain((0..65).rev()) {
            scanner.tags.clear();
            for _ in 0..depth {
                scanner.tags.push(Tag::for_name(b"DIV"));
            }
            let snapshot = serialized(&mut scanner);
            assert_eq!(snapshot.len(), depth + 4);
            assert!(scanner.tags.matches(&snapshot));
            // Equality must cover the header and all entries, including the
            // ends and overlap boundaries of possible fixed-width comparisons.
            for offset in 0..snapshot.len() {
                let mut different = snapshot.clone();
                different[offset] ^= 0xff;
                assert!(
                    !scanner.tags.matches(&different),
                    "depth={depth}, byte={offset}"
                );
            }
            let mut restored = Scanner::default();
            restored.deserialize(&snapshot);
            assert_eq!(restored.tags, scanner.tags);
            for _ in 0..depth {
                scanner.tags.pop();
                restored.tags.pop();
                let snapshot = serialized(&mut scanner);
                assert_eq!(serialized(&mut restored), snapshot);
                assert!(scanner.tags.matches(&snapshot));
                assert!(restored.tags.matches(&snapshot));
            }
        }
    }

    #[test]
    fn tag_name_classification_table_matches_c_locale() {
        for c in -1..=256 {
            let expected = if matches!(c, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x2d | 0x3a) {
                to_upper(c) as u8
            } else {
                0
            };
            assert_eq!(
                TAG_NAME_CHARS.get(c as usize).copied().unwrap_or(0),
                expected
            );
        }
    }

    #[test]
    fn short_and_long_names_preserve_c_scanning_at_buffer_boundaries() {
        let mut long_name = Vec::new();
        // Include short names after long ones to catch stale-buffer reuse.
        for length in [0, 1, 10, 15, 16, 17, 255, 256, 1024, 17, 16, 15, 1, 0] {
            let prefix: String = "aZ9-:".chars().cycle().take(length).collect();
            for suffix in ["", ">", " ", "_more", "\0more", "é", "\u{2003}"] {
                let input = format!("{prefix}{suffix}");
                let mut reference = TestLexer::new(&input);
                let mut expected = Vec::new();
                loop {
                    let c = reference.lookahead();
                    if !matches!(c, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x2d | 0x3a) {
                        break;
                    }
                    expected.push(to_upper(c) as u8);
                    reference.advance(false);
                }

                let mut lexer = TestLexer::new(&input);
                let mut short_name = [0xa5; 16];
                let c = lexer.lookahead();
                let capacity = long_name.capacity();
                let name = scan_tag_name(&mut lexer, &mut long_name, &mut short_name, c);
                assert_eq!(name, expected, "{input:?}");
                assert_eq!(lexer.position, reference.position, "{input:?}");
                assert_eq!(lexer.calls, reference.calls, "{input:?}");
                if length < short_name.len() {
                    assert_eq!(long_name.capacity(), capacity);
                }
            }
        }
    }

    #[test]
    fn builtin_names_do_not_allocate_a_name_buffer() {
        for &(name, _) in TAG_TYPES_BY_TAG_NAME {
            let input = std::str::from_utf8(name).unwrap();
            let mut scanner = Scanner::default();
            assert!(scan(&mut scanner, input, &[START_TAG_NAME]).0);
            assert_eq!(scanner.long_tag_name.capacity(), 0);
            let (_, end) = scan(&mut scanner, input, &[END_TAG_NAME]);
            assert_eq!(end.symbol, END_TAG_NAME as u16);
            assert_eq!(scanner.long_tag_name.capacity(), 0);
            assert!(scanner.tags.is_empty());
        }
    }

    #[test]
    fn scanning_reuses_names_without_truncating_live_custom_tags() {
        let long_name = "x".repeat(300);
        let mut scanner = with_tags(&["DIV"]);
        assert!(scan(&mut scanner, &long_name, &[START_TAG_NAME]).0);
        assert_eq!(
            scanner.tags.last().unwrap().custom_tag_name,
            vec![b'X'; 300]
        );
        let capacity = scanner.long_tag_name.capacity();
        let (_, wrong_end) = scan(&mut scanner, &long_name[..255], &[END_TAG_NAME]);
        assert_eq!(wrong_end.symbol, ERRONEOUS_END_TAG_NAME as u16);
        assert_eq!(scanner.tags.len(), 2);
        let (_, right_end) = scan(&mut scanner, &long_name, &[END_TAG_NAME]);
        assert_eq!(right_end.symbol, END_TAG_NAME as u16);
        assert_eq!(scanner.tags, with_tags(&["DIV"]).tags);
        assert!(scanner.tags.custom.is_empty());
        assert_eq!(scanner.long_tag_name.capacity(), capacity);
    }

    #[test]
    fn start_names_are_case_insensitive_and_use_c_locale_classes() {
        for (input, name, symbol, position) in [
            ("sCrIpT>", "SCRIPT", SCRIPT_START_TAG_NAME, 6),
            ("style ", "STYLE", STYLE_START_TAG_NAME, 5),
            ("DiV>", "DIV", START_TAG_NAME, 3),
            ("x-Ab:9>", "X-AB:9", START_TAG_NAME, 6),
            ("0-d>", "0-D", START_TAG_NAME, 3),
            ("div_foo", "DIV", START_TAG_NAME, 3),
            ("p\u{e9}>", "P", START_TAG_NAME, 1),
        ] {
            let mut scanner = Scanner::default();
            let (accepted, lexer) = scan(&mut scanner, input, &[START_TAG_NAME]);
            assert!(accepted, "{input:?}");
            assert_eq!(lexer.symbol, symbol as u16);
            assert_eq!(lexer.position, position);
            assert_eq!(lexer.end, None);
            assert_eq!(scanner.tags, with_tags(&[name]).tags);
        }
        for input in ["", "_x", "\u{e9}>", "\u{2003}div>", "\0div>"] {
            let mut scanner = Scanner::default();
            assert!(!scan(&mut scanner, input, &[START_TAG_NAME]).0, "{input:?}");
            assert!(scanner.tags.is_empty());
        }
        let (_, lexer) = scan(
            &mut Scanner::default(),
            " \t\n\x0b\x0c\rbr>",
            &[START_TAG_NAME],
        );
        for i in 0..6 {
            assert_eq!(lexer.calls.borrow()[i], Call::Advance(i, true));
        }
    }

    #[test]
    fn end_names_match_only_the_top_tag_and_custom_names_exactly() {
        let mut scanner = with_tags(&["DIV", "X-ONE"]);
        for name in ["div>", "x-two>"] {
            let (accepted, lexer) = scan(&mut scanner, name, &[END_TAG_NAME]);
            assert!(accepted);
            assert_eq!(lexer.symbol, ERRONEOUS_END_TAG_NAME as u16);
            assert_eq!(scanner.tags.len(), 2);
        }
        let (accepted, lexer) = scan(&mut scanner, "x-oNe>", &[END_TAG_NAME]);
        assert!(accepted);
        assert_eq!(lexer.symbol, END_TAG_NAME as u16);
        assert_eq!(scanner.tags, with_tags(&["DIV"]).tags);
        assert!(!scan(&mut scanner, ">", &[END_TAG_NAME]).0);
    }

    #[test]
    fn streamed_builtin_closes_match_collected_names() {
        for &(parent_name, parent_kind) in TAG_TYPES_BY_TAG_NAME {
            if parent_kind == TagType::Custom {
                continue;
            }
            let spelling = std::str::from_utf8(parent_name).unwrap();
            for prefix in [
                spelling.to_owned(),
                spelling.to_ascii_lowercase(),
                spelling[..spelling.len() - 1].to_owned(),
                String::new(),
            ] {
                for suffix in [">", "X>", "-tail>", "é>", "\0>", "\u{11}>"] {
                    let input = format!("{prefix}{suffix}");
                    let mut expected = with_tags(&[spelling]);
                    let mut reference = TestLexer::new(&input);
                    let mut short = [0; 16];
                    let c = reference.lookahead();
                    let name =
                        scan_tag_name(&mut reference, &mut expected.long_tag_name, &mut short, c);
                    let accepted = !name.is_empty();
                    if accepted {
                        if expected.tags.last_matches_name(name) {
                            expected.tags.pop();
                            reference.set_result_symbol(END_TAG_NAME as u16);
                        } else {
                            reference.set_result_symbol(ERRONEOUS_END_TAG_NAME as u16);
                        }
                    }
                    let mut actual = with_tags(&[spelling]);
                    let mut lexer = TestLexer::new(&input);
                    let c = lexer.lookahead();
                    assert_eq!(
                        actual.scan_end_tag_name(&mut lexer, c),
                        accepted,
                        "{input:?}"
                    );
                    assert_eq!(actual.tags, expected.tags, "{input:?}");
                    assert_eq!(lexer.position, reference.position, "{input:?}");
                    assert_eq!(lexer.calls, reference.calls, "{input:?}");
                }
            }
        }
    }

    #[test]
    fn streamed_implicit_closes_preserve_recovery_and_callbacks() {
        // C's closing-tag branch, collecting the entire name before deciding
        // whether it matches the parent or triggers type-based recovery.
        fn reference(scanner: &mut Scanner, lexer: &mut TestLexer) -> bool {
            lexer.advance(false); // '/'
            let c = lexer.lookahead();
            let mut short = [0; 16];
            let name = scan_tag_name(lexer, &mut scanner.long_tag_name, &mut short, c);
            if name.is_empty() && !lexer.eof() {
                return false;
            }
            let next = Tag::for_name(name);
            if scanner.tags.last() == Some(next) {
                return false;
            }
            if scanner.tags.contains_kind(next.kind) {
                scanner.tags.pop();
                lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
                return true;
            }
            false
        }

        let mut parents: Vec<_> = TAG_TYPES_BY_TAG_NAME
            .iter()
            .map(|&(name, _)| Tag::for_name(name))
            .collect();
        parents.extend([
            Tag::default(),
            Tag {
                kind: TagType::EndOfVoidTags,
                custom_tag_name: &[],
            },
            Tag {
                kind: TagType::Custom,
                custom_tag_name: b"DIV",
            },
            Tag::for_name(b"X-CUSTOM"),
        ]);
        let long_tail = "-long".repeat(60);
        for parent in parents {
            let spelling = if parent.kind == TagType::Custom {
                parent.custom_tag_name
            } else {
                parent.kind.name()
            };
            let spelling = std::str::from_utf8(spelling).unwrap();
            for length in 0..=spelling.len() {
                let prefix = spelling[..length].to_ascii_lowercase();
                for suffix in ["", ">", "X>", "é>", "\0>", "\u{11}>", &long_tail] {
                    let input = format!("/{prefix}{suffix}");
                    let make_scanner = || Scanner {
                        tags: [Tag::for_name(b"X-ROOT"), Tag::for_name(b"DIV"), parent]
                            .into_iter()
                            .collect(),
                        ..Scanner::default()
                    };
                    let mut expected = make_scanner();
                    let mut reference_lexer = TestLexer::new(&input);
                    let accepted = reference(&mut expected, &mut reference_lexer);
                    let mut actual = make_scanner();
                    let mut lexer = TestLexer::new(&input);
                    assert_eq!(
                        actual.scan_implicit_end_tag(&mut lexer, i32::from(b'/')),
                        accepted,
                        "parent={parent:?}, input={input:?}",
                    );
                    assert_eq!(actual.tags, expected.tags, "{input:?}");
                    assert_eq!(lexer.position, reference_lexer.position, "{input:?}");
                    assert_eq!(lexer.calls, reference_lexer.calls, "{input:?}");
                }
            }
        }
    }

    #[test]
    fn implicit_opening_lookahead_matches_collected_names_for_every_parent() {
        // C's opening branch always collects/classifies a name. Compare its
        // state and callbacks even for failed scans, including EOF queries.
        fn reference(scanner: &mut Scanner, lexer: &mut TestLexer) -> bool {
            if scanner.tags.last().is_some_and(|tag| tag.is_void()) {
                scanner.tags.pop();
                lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
                return true;
            }
            let mut short = [0; 16];
            let c = lexer.lookahead();
            let name = scan_tag_name(lexer, &mut scanner.long_tag_name, &mut short, c);
            if name.is_empty() && !lexer.eof() {
                return false;
            }
            let next = Tag::for_name(name);
            if scanner.tags.last().is_some_and(|parent| {
                !parent.can_contain(&next)
                    || (matches!(parent.kind, TagType::Html | TagType::Head | TagType::Body)
                        && lexer.eof())
            }) {
                scanner.tags.pop();
                lexer.set_result_symbol(IMPLICIT_END_TAG as u16);
                return true;
            }
            false
        }

        let mut parents: Vec<_> = TAG_TYPES_BY_TAG_NAME
            .iter()
            .map(|&(name, _)| Some(Tag::for_name(name)))
            .collect();
        parents.extend([
            None,
            Some(Tag::default()),
            Some(Tag {
                kind: TagType::EndOfVoidTags,
                custom_tag_name: &[],
            }),
            Some(Tag {
                kind: TagType::Custom,
                custom_tag_name: b"P",
            }),
            Some(Tag::for_name(b"X-CUSTOM")),
        ]);
        let mut names: Vec<_> = TAG_TYPES_BY_TAG_NAME
            .iter()
            .map(|&(name, _)| std::str::from_utf8(name).unwrap().to_ascii_lowercase())
            .collect();
        names.extend([
            String::new(),
            "-x:12".to_owned(),
            "0".to_owned(),
            "é".to_owned(),
            "\u{10000}".to_owned(),
            "X-".repeat(300),
        ]);
        for parent in parents {
            for name in &names {
                for suffix in ["", ">", "\0x", "é>", " >"] {
                    let input = format!("{name}{suffix}");
                    let make_scanner = || Scanner {
                        tags: parent.into_iter().collect(),
                        ..Scanner::default()
                    };
                    let mut expected = make_scanner();
                    let mut reference_lexer = TestLexer::new(&input);
                    let accepted = reference(&mut expected, &mut reference_lexer);
                    let mut actual = make_scanner();
                    let mut lexer = TestLexer::new(&input);
                    let c = lexer.lookahead();
                    assert_eq!(
                        actual.scan_implicit_end_tag(&mut lexer, c),
                        accepted,
                        "parent={parent:?}, input={input:?}",
                    );
                    assert_eq!(actual.tags, expected.tags, "{input:?}");
                    assert_eq!(lexer.position, reference_lexer.position, "{input:?}");
                    assert_eq!(lexer.end, reference_lexer.end, "{input:?}");
                    assert_eq!(lexer.calls, reference_lexer.calls, "{input:?}");
                }
            }
        }
    }

    #[test]
    fn all_containment_rules() {
        for &(parent_name, parent_kind) in TAG_TYPES_BY_TAG_NAME {
            let parent = Tag::for_name(parent_name);
            for &(child_name, child_kind) in TAG_TYPES_BY_TAG_NAME {
                let forbidden = match parent_kind {
                    TagType::Li => child_name == b"LI",
                    TagType::Dt | TagType::Dd => {
                        matches!(child_name, b"DT" | b"DD")
                    }
                    TagType::P => TAG_TYPES_NOT_ALLOWED_IN_PARAGRAPHS.contains(&child_kind),
                    TagType::Colgroup => child_name != b"COL",
                    TagType::Rb | TagType::Rt | TagType::Rp => {
                        matches!(child_name, b"RB" | b"RT" | b"RP")
                    }
                    TagType::Optgroup => child_name == b"OPTGROUP",
                    TagType::Tr => child_name == b"TR",
                    TagType::Td | TagType::Th => matches!(child_name, b"TD" | b"TH" | b"TR"),
                    _ => false,
                };
                assert_eq!(parent.can_contain(&Tag::for_name(child_name)), !forbidden);
            }
        }
    }

    #[test]
    fn implicit_closes_are_zero_width_and_pop_only_one_entry() {
        let mut scanner = with_tags(&["UL", "LI"]);
        let (accepted, lexer) = scan(&mut scanner, "<li>", &[IMPLICIT_END_TAG]);
        assert!(accepted);
        assert_eq!(lexer.symbol, IMPLICIT_END_TAG as u16);
        assert_eq!(lexer.end, Some(0));
        assert_eq!(lexer.position, 3);
        assert_eq!(scanner.tags, with_tags(&["UL"]).tags);
        assert_eq!(
            lexer.calls.into_inner(),
            [
                Call::MarkEnd(0),
                Call::Advance(0, false),
                Call::Advance(1, false),
                Call::Advance(2, false),
                Call::Result(IMPLICIT_END_TAG as u16),
            ]
        );

        let mut scanner = with_tags(&["DIV", "SPAN", "P"]);
        assert!(scan(&mut scanner, "</div>", &[IMPLICIT_END_TAG]).0);
        assert_eq!(scanner.tags, with_tags(&["DIV", "SPAN"]).tags);
        assert!(scan(&mut scanner, "</div>", &[IMPLICIT_END_TAG]).0);
        assert_eq!(scanner.tags, with_tags(&["DIV"]).tags);
        assert!(!scan(&mut scanner, "</div>", &[IMPLICIT_END_TAG]).0);
        assert!(!scan(&mut scanner, "</other>", &[IMPLICIT_END_TAG]).0);
    }

    #[test]
    fn implicit_custom_recovery_compares_type_not_name() {
        let mut scanner = with_tags(&["X-ONE", "DIV"]);
        assert!(scan(&mut scanner, "</x-two>", &[IMPLICIT_END_TAG]).0);
        assert_eq!(scanner.tags, with_tags(&["X-ONE"]).tags);
        assert!(!scan(&mut scanner, "</x-one>", &[IMPLICIT_END_TAG]).0);
        assert!(scan(&mut scanner, "</x-two>", &[IMPLICIT_END_TAG]).0);
        assert!(scanner.tags.is_empty());
    }

    #[test]
    fn void_tags_and_eof_implicit_closes() {
        let mut scanner = with_tags(&["BR"]);
        let (accepted, lexer) = scan(&mut scanner, "<?>", &[IMPLICIT_END_TAG]);
        assert!(accepted);
        assert_eq!(lexer.position, 1);
        assert_eq!(lexer.end, Some(0));
        assert!(scanner.tags.is_empty());
        assert_eq!(
            lexer.calls.into_inner(),
            [
                Call::MarkEnd(0),
                Call::Advance(0, false),
                Call::Result(IMPLICIT_END_TAG as u16),
            ]
        );

        for (parent, closes) in [
            ("HTML", true),
            ("HEAD", true),
            ("BODY", true),
            ("COLGROUP", true),
            ("BR", true),
            ("DIV", false),
            ("P", false),
            ("X-ONE", false),
        ] {
            let mut scanner = with_tags(&[parent]);
            assert_eq!(
                scan(&mut scanner, "", &[IMPLICIT_END_TAG]).0,
                closes,
                "{parent}"
            );
        }
        let (_, lexer) = scan(&mut with_tags(&["HTML"]), "", &[IMPLICIT_END_TAG]);
        assert_eq!(
            lexer.calls.into_inner(),
            [
                Call::Eof(0),
                Call::Eof(0),
                Call::Result(IMPLICIT_END_TAG as u16)
            ]
        );
        // An embedded NUL has zero lookahead but is not EOF.
        assert!(!scan(&mut with_tags(&["HTML"]), "\0x", &[IMPLICIT_END_TAG]).0);
        assert!(!scan(&mut with_tags(&["BR"]), "</div>", &[IMPLICIT_END_TAG]).0);
    }

    #[test]
    fn self_closing_delimiters_preserve_empty_stack_result() {
        let mut scanner = with_tags(&["DIV"]);
        let (accepted, lexer) = scan(&mut scanner, "/>", &[SELF_CLOSING_TAG_DELIMITER]);
        assert!(accepted);
        assert_eq!(lexer.symbol, SELF_CLOSING_TAG_DELIMITER as u16);
        assert!(scanner.tags.is_empty());
        let (accepted, lexer) = scan(&mut scanner, "/>", &[SELF_CLOSING_TAG_DELIMITER]);
        assert!(accepted);
        assert_eq!(lexer.symbol, u16::MAX);
        assert_eq!(lexer.position, 2);
        assert_eq!(lexer.end, None);
        let (accepted, lexer) = scan(&mut scanner, "/ >", &[SELF_CLOSING_TAG_DELIMITER]);
        assert!(!accepted);
        assert_eq!(lexer.position, 1);
    }

    #[test]
    fn comments_ignore_valid_symbols_and_preserve_callback_order() {
        let (accepted, lexer) = scan(&mut Scanner::default(), "<!---->", &[]);
        assert!(accepted);
        assert_eq!(
            lexer.calls.into_inner(),
            [
                Call::MarkEnd(0),
                Call::Advance(0, false),
                Call::Advance(1, false),
                Call::Advance(2, false),
                Call::Advance(3, false),
                Call::Advance(4, false),
                Call::Advance(5, false),
                Call::Result(COMMENT as u16),
                Call::Advance(6, false),
                Call::MarkEnd(7),
            ]
        );
        for input in ["<!-->", "<!--->", "<!-x", "<!x", "<!--a--x>", "<!--a\0-->"] {
            assert!(
                !scan(&mut Scanner::default(), input, &[COMMENT]).0,
                "{input:?}"
            );
        }
        for input in ["<!--a--->", "<!--a->b-->", "<!--a-->extra"] {
            assert!(
                scan(&mut Scanner::default(), input, &[COMMENT]).0,
                "{input:?}"
            );
        }
    }

    #[test]
    fn raw_text_delimiter_lookahead_and_partial_matches() {
        for (input, position, end) in [
            ("", 0, 0),
            ("abc", 3, 3),
            ("</sCrIpT>", 7, 0),
            ("a</SCRIPT>", 8, 1),
            ("a</SCRIPTING>", 8, 1),
            ("a</SCR", 6, 1),
            ("a<", 2, 1),
            ("<</SCRIPT>", 10, 10),
            ("abc\0more", 3, 3),
        ] {
            let mut scanner = with_tags(&["SCRIPT"]);
            let (accepted, lexer) = scan(&mut scanner, input, &[RAW_TEXT]);
            assert!(accepted, "{input:?}");
            assert_eq!(lexer.symbol, RAW_TEXT as u16);
            assert_eq!(lexer.position, position, "{input:?}");
            assert_eq!(lexer.end, Some(end), "{input:?}");
            assert_eq!(scanner.tags.len(), 1);
        }
        for parent in ["STYLE", "DIV", "X-A"] {
            let (_, lexer) = scan(&mut with_tags(&[parent]), " </sTyLe>", &[RAW_TEXT]);
            assert_eq!(lexer.position, 7);
            assert_eq!(lexer.end, Some(1));
            assert_eq!(lexer.calls.borrow()[1], Call::Advance(0, false));
        }
        let (accepted, lexer) = scan(&mut Scanner::default(), "abc", &[RAW_TEXT]);
        assert!(!accepted);
        assert!(lexer.calls.into_inner().is_empty());
    }

    #[test]
    fn raw_text_run_boundaries_match_character_at_a_time_scanning() {
        // A direct model of C's loop, including the consumed mismatching '<'.
        for (parent, delimiter) in [("SCRIPT", b"</SCRIPT".as_slice()), ("STYLE", b"</STYLE")] {
            for prefix_len in 0..delimiter.len() {
                let prefix = std::str::from_utf8(&delimiter[..prefix_len]).unwrap();
                for mismatch in ["", "x", "<", ">", "\0", "é"] {
                    for tail in ["", "abc", "</sCrIpT>", "</sTyLe>", "<<</SCRIPT>"] {
                        let input = format!("abc{prefix}{mismatch}{tail}");
                        let mut reference = TestLexer::new(&input);
                        reference.mark_end();
                        let mut index = 0;
                        while reference.lookahead() != 0 {
                            if to_upper(reference.lookahead()) == i32::from(delimiter[index]) {
                                index += 1;
                                if index == delimiter.len() {
                                    break;
                                }
                                reference.advance(false);
                            } else {
                                index = 0;
                                reference.advance(false);
                                reference.mark_end();
                            }
                        }
                        let (accepted, lexer) =
                            scan(&mut with_tags(&[parent]), &input, &[RAW_TEXT]);
                        assert!(accepted);
                        assert_eq!(
                            (lexer.position, lexer.end),
                            (reference.position, reference.end),
                            "{parent}: {input:?}"
                        );
                        let advances = |lexer: &TestLexer| {
                            lexer
                                .calls
                                .borrow()
                                .iter()
                                .filter_map(|call| match call {
                                    Call::Advance(position, skip) => Some((*position, *skip)),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                        };
                        assert_eq!(advances(&lexer), advances(&reference));
                    }
                }
            }
        }
    }

    #[test]
    fn raw_text_is_disabled_when_start_or_end_names_are_valid() {
        for symbols in [vec![RAW_TEXT, START_TAG_NAME], vec![RAW_TEXT, END_TAG_NAME]] {
            let mut scanner = with_tags(&["SCRIPT"]);
            let (accepted, lexer) = scan(&mut scanner, "abc", &symbols);
            assert!(!accepted);
            assert_eq!(lexer.position, 0);
        }
        let mut scanner = with_tags(&["DIV"]);
        let (accepted, lexer) = scan(&mut scanner, "div>", &[START_TAG_NAME, END_TAG_NAME]);
        assert!(accepted);
        assert_eq!(lexer.symbol, START_TAG_NAME as u16);
        assert_eq!(scanner.tags.len(), 2);
    }
}

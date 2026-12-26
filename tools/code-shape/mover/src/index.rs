//! rust-analyzer's SCIP index of the tree, as the mover reads it: each file's occurrences, positions as a line and a
//! UTF-8 byte column (an index in another encoding is refused), each symbol read once. Documents are read one at a time,
//! so the whole index is never held decoded. The types of locals and fields are kept, as their signatures give them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use protobuf::CodedInputStream;
use protobuf::rt::WireType;
use scip::types::descriptor::Suffix;
use scip::types::{Document, PositionEncoding};

use crate::syms::{ModPath, Sym};

/// One occurrence: where it is, its symbol's number, whether it defines the symbol, and the first line of what it
/// encloses (a definition's: its item's, docs and attributes included), when the index gives one.
#[derive(Clone, Copy, Debug)]
pub struct Occ {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub sym: u32,
    pub def: bool,
    pub first: Option<u32>,
}

#[derive(Default)]
pub struct Index {
    /// Each file's occurrences, by its path from the tree's root, `/` between folders.
    pub files: BTreeMap<String, Vec<Occ>>,
    /// Each symbol as written, by number.
    pub names: Vec<String>,
    /// Each symbol read (none for a local one), by number.
    pub syms: Vec<Option<Sym>>,
    /// Each symbol's definition: its file and the occurrence's place in that file's list (the first, when several).
    pub defs: HashMap<u32, (String, usize)>,
    numbers: HashMap<String, u32>,
    /// The type a local (by its file and symbol) or a field (by its symbol, the file empty) is declared with, as its
    /// signature writes it after the name (`let l: &Lack`, `pub kind: Kind`).
    types: HashMap<(String, u32), String>,
}

impl Index {
    pub fn read(path: &Path) -> Result<Index, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let bad = |e: protobuf::Error| format!("{}: {e}", path.display());
        let mut input = CodedInputStream::from_bytes(&bytes);
        let mut index = Index::default();
        while let Some(tag) = input.read_raw_tag_or_eof().map_err(bad)? {
            let wire = WireType::new(tag & 7).ok_or_else(|| format!("{}: wire type {}", path.display(), tag & 7))?;
            if tag >> 3 == 2 && wire == WireType::LengthDelimited {
                let doc: Document = input.read_message().map_err(bad)?;
                index.add(doc)?;
            } else {
                input.skip_field(wire).map_err(bad)?;
            }
        }
        Ok(index)
    }

    fn add(&mut self, doc: Document) -> Result<(), String> {
        let file = doc.relative_path.replace('\\', "/");
        let encoding = doc.position_encoding.enum_value();
        if encoding != Ok(PositionEncoding::UTF8CodeUnitOffsetFromLineStart) {
            return Err(format!("{file}: positions as {encoding:?}, not UTF-8 bytes"));
        }
        for s in &doc.symbols {
            let Some((_, ty)) = s.signature_documentation.as_ref().and_then(|d| d.text.split_once(": ")) else { continue };
            let local = s.symbol.starts_with("local ");
            let field = || Sym::parse(&s.symbol).is_some_and(|y| {
                let n = y.descs.len();
                n >= 2 && matches!(y.descs[n - 1].1, Suffix::Term) && matches!(y.descs[n - 2].1, Suffix::Type)
            });
            if local || field() {
                let sym = self.number(&s.symbol);
                let key = if local { file.clone() } else { String::new() };
                self.types.insert((key, sym), ty.trim().to_string());
            }
        }
        let mut occs = Vec::with_capacity(doc.occurrences.len());
        for o in doc.occurrences {
            if o.symbol.is_empty() {
                continue;
            }
            let (line, col, end_line, end_col) = match o.range[..] {
                [l, c, e] => (l, c, l, e),
                [l, c, el, e] => (l, c, el, e),
                _ => return Err(format!("{file}: a range of {} numbers", o.range.len())),
            };
            let sym = self.number(&o.symbol);
            let def = o.symbol_roles & 1 != 0;
            if def {
                self.defs.entry(sym).or_insert_with(|| (file.clone(), occs.len()));
            }
            let first = o.enclosing_range.first().map(|&l| l as u32);
            occs.push(Occ { line: line as u32, col: col as u32, end_line: end_line as u32, end_col: end_col as u32, sym, def, first });
        }
        self.files.insert(file, occs);
        Ok(())
    }

    fn number(&mut self, symbol: &str) -> u32 {
        if let Some(&n) = self.numbers.get(symbol) {
            return n;
        }
        let n = self.names.len() as u32;
        self.names.push(symbol.to_string());
        self.syms.push(Sym::parse(symbol));
        self.numbers.insert(symbol.to_string(), n);
        n
    }

    /// The type symbol `n` is declared with: a local's in `file`, or a field's ([`Index::types`]).
    pub fn type_of(&self, file: &str, n: u32) -> Option<&str> {
        let local = self.names[n as usize].starts_with("local ");
        let key = if local { file.to_string() } else { String::new() };
        self.types.get(&(key, n)).map(String::as_str)
    }

    pub fn sym(&self, n: u32) -> Option<&Sym> {
        self.syms[n as usize].as_ref()
    }

    /// The module a file is the body of: the module it defines at its very start.
    pub fn file_module(&self, file: &str) -> Option<ModPath> {
        self.files.get(file)?.iter().filter(|o| o.def && o.line == 0 && o.col == 0).find_map(|o| self.sym(o.sym)?.module())
    }
}

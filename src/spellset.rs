//! Set files: a player's `SpellData.cgr`, read only to take four numbers out of it.
//!
//! The game keeps the spells a deer has collected in four stacks (antlers, mask, pelt, shapeshift), each a one-column
//! table in that file; the last row is the top of the stack. A set is one spell per stack. The launcher reads the
//! stacks here, the player picks a spell of each (by default what the game itself showed when it loaded such a file),
//! and only the four numbers go to the server ([`crate::client::set_set`]), which checks them against what the game
//! can draw.
//!
//! The file is only read: never written, copied into the game or sent anywhere. A set file is a graph the game would
//! run, so it never goes near the game from here; and nothing in it is trusted: it is read with a size limit, by the
//! never-panicking chunk walker, and only finite numbers come out.

use std::io::Read;
use std::path::Path;

use crate::cgr::{chunks, CgrFile};

/// Set files are a few KB (the largest known one is under 10 KB); anything bigger isn't one.
pub const MAX_FILE: u64 = 64 * 1024;
/// Spells per stack, at most (the longest known stack has under 100).
pub const MAX_ROWS: u32 = 1024;

/// The four stacks, in the order of a set (`antlers,mask,pelt,shapeshift`).
pub const SLOTS: [&str; 4] = ["antlers", "mask", "pelt", "shapeshift"];
const TABLES: [&str; 4] = ["Spell Antlers Inventory", "Spell Mask Inventory", "Spell Skin Inventory", "Spell Body Inventory"];
const COLUMN: &str = "Type";

/// A spell per stack: how far from the top (0 = the top spell), or None for no spell (`0`).
pub type Choice = [Option<usize>; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct SetFile {
    /// The four stacks, bottom first (as stored).
    pub stacks: [Vec<f32>; 4],
}

fn text(v: &[u8]) -> &[u8] {
    let end = v.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    &v[..end]
}

const NOT_A_SET: &str = "This isn't a set file (SpellData.cgr): its spell lists weren't found.";

impl SetFile {
    /// Read a set file from disk (at most [`MAX_FILE`] bytes).
    pub fn read(path: &Path) -> Result<SetFile, String> {
        let f = std::fs::File::open(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
        let mut data = Vec::new();
        f.take(MAX_FILE + 1).read_to_end(&mut data).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
        if data.len() as u64 > MAX_FILE {
            return Err(format!("This file is too big to be a set file (more than {} KB).", MAX_FILE / 1024));
        }
        SetFile::parse(&data)
    }

    /// The stacks of a set file's bytes. Never panics.
    pub fn parse(file: &[u8]) -> Result<SetFile, String> {
        if file.len() as u64 > MAX_FILE {
            return Err(format!("This file is too big to be a set file (more than {} KB).", MAX_FILE / 1024));
        }
        let c = CgrFile::parse(file).map_err(|_| NOT_A_SET.to_string())?;
        let body = &c.body;
        let ch = chunks(body);
        let mut found: [Option<Vec<f32>>; 4] = Default::default();
        let mut i = 0;
        while i < ch.len() {
            let is_table = &ch[i].tag == b"ATTN";
            let slot = if is_table { ch[i].value(body).and_then(|v| TABLES.iter().position(|t| text(v) == t.as_bytes())) } else { None };
            i += 1;
            let Some(slot) = slot else { continue };
            if found[slot].is_some() {
                return Err(format!("This set file has two {} lists; it isn't one the game wrote.", SLOTS[slot]));
            }
            // ATCC (one column) .. ATCN "Type" .. ATRC (rows), then the rows: ATRS + ATRD (a 4-byte float) each
            let mut columns = None;
            let mut column_ok = false;
            let mut rows: Option<u32> = None;
            let mut values = Vec::new();
            while i < ch.len() {
                let c = ch[i];
                match &c.tag {
                    b"ATCC" => columns = c.u32(body),
                    b"ATCN" => column_ok = c.value(body).is_some_and(|v| text(v) == COLUMN.as_bytes()),
                    b"ATRC" => rows = c.u32(body),
                    b"ATRD" => {
                        let v = c.value(body).filter(|v| v.len() == 4).ok_or_else(|| format!("A {} spell in this file isn't a number.", SLOTS[slot]))?;
                        let f = f32::from_le_bytes([v[0], v[1], v[2], v[3]]);
                        if !f.is_finite() {
                            return Err(format!("A {} spell in this file isn't a number.", SLOTS[slot]));
                        }
                        values.push(f);
                    }
                    t if t.starts_with(b"AT") && t != b"ATTN" => {}
                    // the table ends where the next part of the graph (or the next table) starts
                    _ => break,
                }
                if values.len() as u64 > u64::from(MAX_ROWS) {
                    return Err(format!("The {} list in this file is too long for a set file.", SLOTS[slot]));
                }
                i += 1;
            }
            if columns != Some(1) || !column_ok || rows != Some(values.len() as u32) {
                return Err(format!("The {} list in this file isn't laid out like the game's; it can't be read.", SLOTS[slot]));
            }
            found[slot] = Some(values);
        }
        let [Some(a), Some(m), Some(p), Some(s)] = found else { return Err(NOT_A_SET.into()) };
        Ok(SetFile { stacks: [a, m, p, s] })
    }

    /// What the game showed after loading this file: the antlers and mask second from the top of their stacks, the
    /// pelt and shapeshift on top. A stack too short for it: no spell there.
    pub fn default_choice(&self) -> Choice {
        let pick = |slot: usize, from_top: usize| (self.stacks[slot].len() > from_top).then_some(from_top);
        [pick(0, 1), pick(1, 1), pick(2, 0), pick(3, 0)]
    }

    /// The spells of a stack as the player sees them: top first.
    pub fn layers(&self, slot: usize) -> Vec<String> {
        self.stacks[slot].iter().rev().map(|&v| number(v)).collect()
    }

    /// The value of a slot for a choice (`0`: no spell; a choice past the bottom of the stack also gives `0`).
    pub fn value(&self, slot: usize, from_top: Option<usize>) -> String {
        let s = &self.stacks[slot];
        from_top.and_then(|k| s.len().checked_sub(k + 1)).map_or_else(|| "0".to_string(), |i| number(s[i]))
    }

    /// The set for a choice: `antlers,mask,pelt,shapeshift`, what the server is asked for.
    pub fn set(&self, choice: &Choice) -> String {
        (0..4).map(|slot| self.value(slot, choice[slot])).collect::<Vec<_>>().join(",")
    }
}

/// A stored spell number as text: the shortest that reads back as the same float (`30`, `1.03`, `9.6875`).
pub fn number(v: f32) -> String {
    let s = format!("{v}");
    if s == "-0" { "0".into() } else { s }
}

/// A set typed by the player (`--values`, the set field): four plain numbers, or why not. The server decides what the
/// game can draw; this only stops what can't be a set at all before anything is sent.
pub fn parse_values(s: &str) -> Result<String, String> {
    let parts: Vec<&str> = s.trim().split(',').map(str::trim).collect();
    let plain = |p: &&str| !p.is_empty() && p.len() <= 12 && p.bytes().all(|b| b.is_ascii_digit() || b == b'.') && p.bytes().filter(|&b| b == b'.').count() <= 1 && p.bytes().any(|b| b.is_ascii_digit());
    if parts.len() != 4 || !parts.iter().all(plain) {
        return Err("A set is four numbers: antlers,mask,pelt,shapeshift (e.g. 30,30,40,0).".into());
    }
    Ok(parts.join(","))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], v: &[u8]) -> Vec<u8> {
        let mut o = tag.to_vec();
        o.extend_from_slice(&(v.len() as u32).to_le_bytes());
        o.extend_from_slice(v);
        o
    }

    fn table(name: &str, rows: &[f32]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(chunk(b"CHNA", format!("{name} Table\0").as_bytes()));
        b.extend(chunk(b"ATTG", &[7; 16]));
        b.extend(chunk(b"ATTN", format!("{name}\0").as_bytes()));
        b.extend(chunk(b"ATCC", &1u32.to_le_bytes()));
        b.extend(chunk(b"ATCN", b"Type\0"));
        b.extend(chunk(b"ATCW", &120u32.to_le_bytes()));
        b.extend(chunk(b"ATCT", &[1; 16]));
        b.extend(chunk(b"ATUI", &[2; 16]));
        b.extend(chunk(b"ATRC", &(rows.len() as u32).to_le_bytes()));
        b.extend(chunk(b"ATCT", b""));
        b.extend(chunk(b"ATCI", &[3; 16]));
        for r in rows {
            b.extend(chunk(b"ATRS", &4u32.to_le_bytes()));
            b.extend(chunk(b"ATRD", &r.to_le_bytes()));
        }
        b.extend(chunk(b"CHIX", &4u32.to_le_bytes()));
        b
    }

    /// A synthetic set file laid out like the game's (with some unrelated graph around the tables), scrambled.
    pub fn set_file(stacks: [&[f32]; 4]) -> Vec<u8> {
        let mut body = b"QVRS".to_vec();
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend(chunk(b"CHNA", b"Load Me cc\0"));
        body.extend(chunk(b"ATTN", b"Spell Inventory\0"));
        body.extend(chunk(b"ATCC", &1u32.to_le_bytes()));
        body.extend(chunk(b"ATCN", b"Spell Collected val\0"));
        body.extend(chunk(b"ATRC", &1u32.to_le_bytes()));
        body.extend(chunk(b"ATRD", &99f32.to_le_bytes()));
        body.extend(chunk(b"CHIX", &1u32.to_le_bytes()));
        for (t, s) in TABLES.iter().zip(stacks) {
            body.extend(table(t, s));
        }
        body.extend(chunk(b"CHNA", b"Save Spell Data cc\0"));
        CgrFile::new_scrambled(body).to_bytes()
    }

    #[test]
    fn reads_the_stacks() {
        // antlers [30, 25], mask [30, 8], pelt [40], no shapeshift (bottom first)
        let f = SetFile::parse(&set_file([&[30.0, 25.0], &[30.0, 8.0], &[40.0], &[]])).unwrap();
        assert_eq!(f.stacks, [vec![30.0, 25.0], vec![30.0, 8.0], vec![40.0], vec![]]);
        assert_eq!(f.default_choice(), [Some(1), Some(1), Some(0), None]);
        assert_eq!(f.set(&f.default_choice()), "30,30,40,0");
        assert_eq!(f.layers(0), ["25", "30"], "top first");
        assert_eq!(f.set(&[Some(0), Some(0), Some(0), None]), "25,8,40,0");
        assert_eq!(f.set(&[None, None, None, None]), "0,0,0,0");
        assert_eq!(f.set(&[Some(5), Some(2), Some(1), Some(0)]), "0,0,0,0", "past the bottom: no spell");
        // decimals as the game stores them come out in their shortest spelling
        let f = SetFile::parse(&set_file([&[1.03, 9.0, 8.0], &[1.0, 9.0, 10.0, 5.0], &[9.0625, 13.0], &[17.0, 4.0]])).unwrap();
        assert_eq!(f.set(&f.default_choice()), "9,10,13,4");
        assert_eq!(f.set(&[Some(2), Some(0), Some(1), Some(1)]), "1.03,5,9.0625,17");
        assert_eq!(f.layers(2), ["13", "9.0625"]);
        // a single antler spell: the game showed none
        let f = SetFile::parse(&set_file([&[1.01], &[19.0, 26.0], &[40.0], &[]])).unwrap();
        assert_eq!(f.set(&f.default_choice()), "0,19,40,0");
        // also an unscrambled file
        let plain = CgrFile::parse(&set_file([&[1.0], &[2.0], &[3.0], &[4.0]])).unwrap().body;
        assert_eq!(SetFile::parse(&plain).unwrap().set(&[Some(0); 4]), "1,2,3,4");
    }

    #[test]
    fn refuses_what_isnt_a_set_file() {
        let not = |b: &[u8]| SetFile::parse(b).unwrap_err();
        assert_eq!(not(b""), NOT_A_SET);
        assert_eq!(not(b"MZ\x90\0 not a graph"), NOT_A_SET);
        assert_eq!(not(b"QVRS\0\0\0\0"), NOT_A_SET, "a graph without the spell lists");
        // a mask list missing
        let mut body = b"QVRS\0\0\0\0".to_vec();
        for t in [TABLES[0], TABLES[2], TABLES[3]] {
            body.extend(table(t, &[1.0]));
        }
        assert_eq!(not(&body), NOT_A_SET);
        // a list twice
        let mut twice = body.clone();
        twice.extend(table(TABLES[1], &[1.0]));
        twice.extend(table(TABLES[1], &[2.0]));
        assert!(not(&twice).contains("two mask lists"));
        // a row count that doesn't match, another column, a value that isn't a float
        let bad = |edit: &dyn Fn(&mut Vec<u8>)| {
            let mut f = CgrFile::parse(&set_file([&[1.0, 2.0], &[2.0], &[3.0], &[4.0]])).unwrap().body;
            edit(&mut f);
            SetFile::parse(&f)
        };
        let find = |f: &[u8], pat: &[u8]| f.windows(pat.len()).position(|w| w == pat).unwrap();
        assert!(bad(&|f| {
            let a = find(f, b"Spell Antlers Inventory\0");
            let i = a + find(&f[a..], b"ATRC");
            f[i + 8] = 9
        })
        .unwrap_err()
        .contains("antlers list"));
        assert!(bad(&|f| {
            let i = find(f, b"ATCN\x05\0\0\0Type");
            f[i + 8] = b'X'
        })
        .is_err());
        for nan in [f32::NAN, f32::INFINITY] {
            assert!(SetFile::parse(&set_file([&[nan], &[2.0], &[3.0], &[4.0]])).unwrap_err().contains("isn't a number"));
        }
        // too big, too many rows
        assert!(not(&vec![0u8; MAX_FILE as usize + 1]).contains("too big"));
        let long = vec![1.0f32; MAX_ROWS as usize + 1];
        let big = set_file([&long, &[2.0], &[3.0], &[4.0]]);
        assert!(big.len() as u64 > MAX_FILE || SetFile::parse(&big).unwrap_err().contains("too long"));
        // garbage never panics
        let good = set_file([&[30.0, 25.0], &[30.0, 8.0], &[40.0], &[]]);
        for cut in 0..good.len() {
            let _ = SetFile::parse(&good[..cut]);
        }
        let plain = CgrFile::parse(&good).unwrap().body;
        for i in 0..plain.len() {
            let mut b = plain.clone();
            b[i] ^= 0xA5;
            let _ = SetFile::parse(&b);
        }
    }

    #[test]
    fn typed_sets() {
        assert_eq!(parse_values(" 30, 30 ,40,0 ").as_deref(), Ok("30,30,40,0"));
        assert_eq!(parse_values("1.03,10,9.6875,4").as_deref(), Ok("1.03,10,9.6875,4"));
        for bad in ["", "1,2,3", "1,2,3,4,5", "-1,0,0,0", "1e3,0,0,0", "a,b,c,d", ".,0,0,0", "1.2.3,0,0,0", "1;2;3;4", "1,2,3,4\n5"] {
            assert!(parse_values(bad).is_err(), "{bad:?}");
        }
    }

    /// The players' set files in a folder named by `DEERMUDA_SET_FILES` (never part of the repository): every one
    /// reads, and gives a set of four numbers.
    #[test]
    fn real_set_files() {
        let Some(dir) = std::env::var_os("DEERMUDA_SET_FILES") else { return };
        let mut files = Vec::new();
        let mut todo = vec![std::path::PathBuf::from(dir)];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    todo.push(p);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("cgr")) {
                    files.push(p);
                }
            }
        }
        assert!(!files.is_empty());
        for p in &files {
            let f = SetFile::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            let set = f.set(&f.default_choice());
            assert_eq!(parse_values(&set).as_deref(), Ok(set.as_str()));
            println!("{set:<24} {}", p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy()).unwrap_or_default());
        }
    }
}

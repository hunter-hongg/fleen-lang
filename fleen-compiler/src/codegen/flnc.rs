//! `.flnc` binary serialization (BYTECODE.md §9).

use super::bytecode::*;

const MAGIC: &[u8; 4] = b"FLNC";

/// Versions this reader accepts: 0.0.1 (v1) through 0.1.0 (v10).
///
/// v2 adds instructions and fills `span_map`; v3 adds the struct
/// instructions and the appended `struct_defs` table (read only for
/// version >= 3); v4 (0.0.4) adds the async/channel instructions
/// 0xC0–0xC7 (0xC0–0xC3 in T05, 0xC4–0xC7 in T07); v5 (0.0.5 T05)
/// adds the pointer / unsafe instructions 0xC8–0xCA; v6 (0.0.6 T06)
/// adds the enum instructions 0xCB–0xCD and the appended `enum_defs`
/// table (read only for version >= 6); v7 (0.0.7 T07) adds one
/// `type_param_count: u32` per `enum_defs` entry (read only for
/// version >= 7); v8 (0.0.8 T07/D13) adds the `PartialApply`
/// instruction 0xCE — content-driven, so a v8 stream differs from v7
/// only by that opcode's presence (no new table; D14).
/// v9 (0.0.11 T05/D7) adds the `NewMap` instruction 0xAF —
/// content-driven, so a v9 stream differs from v8 only by that
/// opcode's presence (no new table; the descriptive `FieldTypeTag::Map = 13`
/// tag lands with it, D7).
/// v10 (0.1.0 A-T11/PLAN §2) adds the tuple instructions
/// 0xA7–0xAA and the descriptive `FieldTypeTag::Tuple = 14` tag —
/// content-driven, so a v10 stream differs from v9 only by those opcodes'
/// presence (no new table; BYTECODE.md §9). `FieldTypeTag` decoding is
/// **version-blind**: `decode_field_tag` accepts any byte `<= 14` in every
/// version, and the opcode gate is what ties a tag to the version that
/// makes it meaningful (BYTECODE.md §9).
/// The field order and widths of every existing table are unchanged
/// (BYTECODE.md §9), so a v1 file reads unmodified.
const READ_VERSIONS: [u16; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// Error produced by `from_bytes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlncError(pub String);

impl std::fmt::Display for FlncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "flnc error: {}", self.0)
    }
}

impl std::error::Error for FlncError {}

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
}

struct R<'a> {
    buf: &'a [u8],
    pos: usize,
}
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], FlncError> {
        if self.pos + n > self.buf.len() {
            return Err(FlncError("truncated input".into()));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, FlncError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, FlncError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, FlncError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, FlncError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    /// Capacity hint for a table of `count` elements whose minimum encoded
    /// size is `min_elem` bytes.
    ///
    /// `count` comes straight out of an untrusted file, so it can name far
    /// more elements than the file could ever hold. `Vec::with_capacity`
    /// allocates up front and **aborts the process** when the allocation
    /// fails, so a hostile `.flnc` would otherwise OOM-kill the reader
    /// instead of being rejected. Clamping to what the remaining bytes can
    /// actually encode keeps the hint useful (valid files still preallocate
    /// exactly once) and makes any oversized count fail as a truncation
    /// error.
    fn capacity_hint(&self, count: usize, min_elem: usize) -> usize {
        let remaining = self.buf.len().saturating_sub(self.pos);
        let min_elem = min_elem.max(1);
        count.min(remaining / min_elem)
    }
    fn i64(&mut self) -> Result<i64, FlncError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

/// Serialize a module to the `.flnc` byte format.
///
/// Writes `module.version` verbatim, so a reader that round-trips a module
/// preserves its version.
pub fn to_bytes(m: &Module) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.bytes(MAGIC);
    w.u16(m.version);

    w.u32(m.constants.len() as u32);
    for c in &m.constants {
        match c {
            Const::Int(v) => {
                w.u8(0);
                w.i64(*v);
            }
            Const::Float(v) => {
                w.u8(1);
                w.u64(v.to_bits());
            }
            Const::Str(s) => {
                w.u8(2);
                w.u32(s.len() as u32);
                w.bytes(s.as_bytes());
            }
        }
    }

    w.u32(m.functions.len() as u32);
    for f in &m.functions {
        w.u32(f.name.0);
        w.u16(f.params);
        w.u16(f.locals);
        w.u8(u8::from(f.is_builtin));
        w.u32(f.code.len() as u32);
        w.bytes(&f.code);
        w.u32(f.span_map.len() as u32);
        for e in f.span_map.iter() {
            w.u32(e.offset);
            w.u32(e.start);
            w.u32(e.end);
        }
    }

    w.u32(m.globals.len() as u32);
    for g in &m.globals {
        w.u32(g.name.0);
        w.u8(u8::from(g.mutable));
    }

    w.u32(m.entry.0);
    // 0.0.3 V02: the appended `struct_defs` table, only in v3+ modules —
    // appending at the very end keeps the v1/v2 layout byte-identical.
    if m.version >= 3 {
        w.u32(m.struct_defs.len() as u32);
        for s in &m.struct_defs {
            w.u32(s.field_types.len() as u32);
            for tag in s.field_types.iter() {
                w.u8(*tag as u8);
            }
        }
    }
    // 0.0.6 T06: the appended `enum_defs` table, only in v6+ modules —
    // appending after `struct_defs` keeps all v1–v5 layout byte-identical.
    // 0.0.7 T07/D8: each entry gains `type_param_count: u32` right after
    // `variant_count`, written only in v7+ modules so the v6 byte stream
    // stays exactly as 0.0.6 produced it (append-only rule).
    if m.version >= 6 {
        w.u32(m.enum_defs.len() as u32);
        for e in &m.enum_defs {
            w.u32(e.variants.len() as u32);
            if m.version >= 7 {
                w.u32(e.type_param_count);
            }
            for v in e.variants.iter() {
                w.u32(v.payload_types.len() as u32);
                for tag in v.payload_types.iter() {
                    w.u8(*tag as u8);
                }
            }
        }
    }
    w.0
}

/// Deserialize a `.flnc` byte stream into a module.
pub fn from_bytes(buf: &[u8]) -> Result<Module, FlncError> {
    let mut r = R { buf, pos: 0 };
    let magic = r.take(4)?;
    if magic != MAGIC {
        return Err(FlncError("bad magic".into()));
    }
    let version = r.u16()?;
    if !READ_VERSIONS.contains(&version) {
        return Err(FlncError(format!("unsupported version {version}")));
    }

    let nc = r.u32()? as usize;
    // Smallest possible constant is a 1-byte tag.
    let mut constants = Vec::with_capacity(r.capacity_hint(nc, 1));
    for _ in 0..nc {
        match r.u8()? {
            0 => constants.push(Const::Int(r.i64()?)),
            1 => constants.push(Const::Float(f64::from_bits(r.u64()?))),
            2 => {
                let len = r.u32()? as usize;
                let bytes = r.take(len)?;
                let s = std::str::from_utf8(bytes)
                    .map_err(|_| FlncError("invalid utf8 in string constant".into()))?;
                constants.push(Const::Str(s.into()));
            }
            t => return Err(FlncError(format!("bad const tag {t}"))),
        }
    }

    let nf = r.u32()? as usize;
    // Smallest function entry is 4 + 2 + 2 + 1 + 4 + 4 = 17 bytes.
    let mut functions = Vec::with_capacity(r.capacity_hint(nf, 17));
    for _ in 0..nf {
        let name = ConstId(r.u32()?);
        if name.0 as usize >= nc {
            return Err(FlncError("func name ConstId out of range".into()));
        }
        let params = r.u16()?;
        let locals = r.u16()?;
        let is_builtin = match r.u8()? {
            0 => false,
            1 => true,
            v => return Err(FlncError(format!("bad is_builtin byte {v}"))),
        };
        let code_len = r.u32()? as usize;
        let code = r.take(code_len)?.to_vec().into_boxed_slice();
        let ns = r.u32()? as usize;
        // Each span entry is 3 u32s = 12 bytes.
        let mut span_map = Vec::with_capacity(r.capacity_hint(ns, 12));
        for _ in 0..ns {
            span_map.push(SpanEntry {
                offset: r.u32()?,
                start: r.u32()?,
                end: r.u32()?,
            });
        }
        functions.push(Func {
            name,
            params,
            locals,
            code,
            span_map: span_map.into_boxed_slice(),
            is_builtin,
        });
    }

    let ng = r.u32()? as usize;
    // Smallest global entry is 4 + 1 = 5 bytes.
    let mut globals = Vec::with_capacity(r.capacity_hint(ng, 5));
    for _ in 0..ng {
        let name = ConstId(r.u32()?);
        if name.0 as usize >= nc {
            return Err(FlncError("global name ConstId out of range".into()));
        }
        let mutable = match r.u8()? {
            0 => false,
            1 => true,
            v => return Err(FlncError(format!("bad mutable byte {v}"))),
        };
        globals.push(Global { name, mutable });
    }

    let entry = FuncId(r.u32()?);
    if entry.0 as usize >= nf {
        return Err(FlncError("entry FuncId out of range".into()));
    }

    // 0.0.3 V02: the appended `struct_defs` table (version-gated).
    let mut struct_defs = Vec::new();
    if version >= 3 {
        let ns = r.u32()? as usize;
        struct_defs = Vec::with_capacity(r.capacity_hint(ns, 4));
        for _ in 0..ns {
            let field_count = r.u32()? as usize;
            let mut tags = Vec::with_capacity(field_count);
            for _ in 0..field_count {
                let byte = r.u8()?;
                let tag = decode_field_tag(byte)?;
                tags.push(tag);
            }
            struct_defs.push(StructDefMeta {
                field_types: tags.into_boxed_slice(),
            });
        }
    }
    // 0.0.6 T06: the appended `enum_defs` table (version-gated).
    // 0.0.7 T07/D8: the `type_param_count: u32` after `variant_count` is
    // read only for version >= 7 — mirrors the writer's gate exactly, so a
    // v6 stream decodes unshifted.
    let mut enum_defs = Vec::new();
    if version >= 6 {
        let ne = r.u32()? as usize;
        // Minimum `enum_defs` entry: `variant_count` (4 bytes) plus, on v7+,
        // the `type_param_count` u32 — used only to preallocate the Vec.
        let min_enum = if version >= 7 { 4 + 4 } else { 4 };
        enum_defs = Vec::with_capacity(r.capacity_hint(ne, min_enum));
        for _ in 0..ne {
            let variant_count = r.u32()? as usize;
            let type_param_count = if version >= 7 { r.u32()? } else { 0 };
            let mut variants = Vec::with_capacity(r.capacity_hint(variant_count, 4));
            for _ in 0..variant_count {
                let payload_count = r.u32()? as usize;
                let mut payload_types = Vec::with_capacity(payload_count);
                for _ in 0..payload_count {
                    payload_types.push(decode_field_tag(r.u8()?)?);
                }
                variants.push(EnumVariantDefMeta {
                    payload_types: payload_types.into_boxed_slice(),
                });
            }
            enum_defs.push(EnumDefMeta {
                variants: variants.into_boxed_slice(),
                type_param_count,
            });
        }
    }

    if r.pos != buf.len() {
        return Err(FlncError("trailing bytes".into()));
    }

    Ok(Module {
        version,
        constants,
        functions,
        globals,
        entry,
        struct_defs,
        enum_defs,
    })
}

fn decode_field_tag(byte: u8) -> Result<FieldTypeTag, FlncError> {
    Ok(match byte {
        0 => FieldTypeTag::Int,
        1 => FieldTypeTag::Float,
        2 => FieldTypeTag::Bool,
        3 => FieldTypeTag::Str,
        4 => FieldTypeTag::Unit,
        5 => FieldTypeTag::Func,
        6 => FieldTypeTag::Result,
        7 => FieldTypeTag::Array,
        8 => FieldTypeTag::Box,
        9 => FieldTypeTag::Ref,
        10 => FieldTypeTag::Struct,
        11 => FieldTypeTag::Range,
        12 => FieldTypeTag::Enum,
        13 => FieldTypeTag::Map,
        // 0.1.0 A-T11: the tuple tag (§5.21).
        14 => FieldTypeTag::Tuple,
        t => return Err(FlncError(format!("bad field type tag {t}"))),
    })
}

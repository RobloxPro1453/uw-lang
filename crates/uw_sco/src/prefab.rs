//! Prefab interchange (S19d, P2-D3): portable JSON document holding a relative
//! group of scene objects (`uw-prefab/1`) plus a small dependency-free JSON
//! reader/writer. Prefabs carry only object fields the `.sco` writer already
//! supports (type, id, tag bytes as hex, variation numbers, relative
//! rotation/position, scale); opaque `unk` is never stored because the target
//! scene's own `unk` policy applies on paste (`EditDoc::add_object`).

use crate::edit::EditError;

pub const PREFAB_FORMAT: &str = "uw-prefab/1";
pub const MAX_PREFAB_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_PREFAB_OBJECTS: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
pub struct PrefabObject {
    pub type_raw: u32,
    pub id: u32,
    pub tag_raw: Vec<u8>,
    pub variation_1: u32,
    pub variation_2: u32,
    /// Position relative to the prefab anchor.
    pub rel_pos: [f32; 3],
    pub matrix: [f32; 9],
    pub scale: Option<[f32; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prefab {
    pub name: String,
    pub objects: Vec<PrefabObject>,
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

pub fn hex_decode(s: &str) -> Result<Vec<u8>, EditError> {
    if s.len() % 2 != 0 {
        return Err(EditError::new(
            "SCO-E-PREFAB-HEX",
            "prefab: hex etiket uzunluğu çift olmalı",
        ));
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..bytes.len()).step_by(2) {
        let hi = hex_val(bytes[i])?;
        let lo = hex_val(bytes[i + 1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_val(b: u8) -> Result<u8, EditError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(EditError::new("SCO-E-PREFAB-HEX", "prefab: geçersiz hex karakteri")),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn fmt_f32(v: f32) -> Result<String, EditError> {
    if !v.is_finite() {
        return Err(EditError::new(
            "SCO-E-NONFINITE",
            "prefab: sonlu olmayan sayı yazılamaz",
        ));
    }
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        Ok(s)
    } else {
        Ok(format!("{s}.0"))
    }
}

fn nums_f32(values: &[f32]) -> Result<String, EditError> {
    let mut out = String::from("[");
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&fmt_f32(*v)?);
    }
    out.push(']');
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(v) => Some(v),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

const MAX_JSON_DEPTH: usize = 48;

impl<'a> JsonParser<'a> {
    fn err(&self, msg: &str) -> EditError {
        EditError::new(
            "SCO-E-PREFAB-JSON",
            format!("prefab JSON hatası (konum {}): {msg}", self.pos),
        )
    }
    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn parse_value(&mut self) -> Result<Json, EditError> {
        self.skip_ws();
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return Err(self.err("iç içe yapı çok derin"));
        }
        let result = match self.peek() {
            Some(b'{') => self.parse_obj(),
            Some(b'[') => self.parse_arr(),
            Some(b'"') => self.parse_str().map(Json::Str),
            Some(b't') => self.parse_lit("true", Json::Bool(true)),
            Some(b'f') => self.parse_lit("false", Json::Bool(false)),
            Some(b'n') => self.parse_lit("null", Json::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_num(),
            _ => Err(self.err("beklenmeyen karakter")),
        };
        self.depth -= 1;
        result
    }
    fn parse_lit(&mut self, lit: &str, value: Json) -> Result<Json, EditError> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(value)
        } else {
            Err(self.err("geçersiz sabit"))
        }
    }
    fn parse_num(&mut self) -> Result<Json, EditError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| self.err("sayı"))?;
        let n: f64 = text.parse().map_err(|_| self.err("sayı okunamadı"))?;
        if !n.is_finite() {
            return Err(self.err("sayı sonlu değil"));
        }
        Ok(Json::Num(n))
    }
    fn parse_str(&mut self) -> Result<String, EditError> {
        if self.peek() != Some(b'"') {
            return Err(self.err("metin bekleniyordu"));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let b = self.peek().ok_or_else(|| self.err("metin kesik"))?;
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.peek().ok_or_else(|| self.err("kaçış kesik"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err(self.err("unicode kaçışı kesik"));
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| self.err("unicode kaçışı"))?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| self.err("unicode kaçışı"))?;
                            self.pos += 4;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| self.err("geçersiz unicode"))?;
                            out.push(ch);
                        }
                        _ => return Err(self.err("bilinmeyen kaçış")),
                    }
                }
                c if c < 0x20 => return Err(self.err("metinde kontrol karakteri")),
                _ => {
                    // Copy one UTF-8 scalar starting at pos-1.
                    let start = self.pos - 1;
                    let s = std::str::from_utf8(&self.bytes[start..])
                        .map_err(|_| self.err("geçersiz UTF-8"))?;
                    let ch = s.chars().next().ok_or_else(|| self.err("metin"))?;
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
    }
    fn parse_arr(&mut self) -> Result<Json, EditError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(self.err("dizi kapanmadı")),
            }
        }
    }
    fn parse_obj(&mut self) -> Result<Json, EditError> {
        if self.bytes.len() > MAX_PREFAB_BYTES {
            return Err(EditError::new(
                "SCO-E-PREFAB-SIZE",
                format!("prefab {} bayt; sınır {MAX_PREFAB_BYTES} bayt", self.bytes.len()),
            ));
        }
        self.pos += 1; // '{'
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("':' bekleniyordu"));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            pairs.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(pairs));
                }
                _ => return Err(self.err("nesne kapanmadı")),
            }
        }
    }
}

pub fn parse_json(text: &str) -> Result<Json, EditError> {
    if text.len() > MAX_PREFAB_BYTES {
        return Err(EditError::new(
            "SCO-E-PREFAB-SIZE",
            format!("prefab {} bayt; sınır {MAX_PREFAB_BYTES} bayt", text.len()),
        ));
    }
    let mut p = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    let value = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(p.err("belge sonunda fazladan veri var"));
    }
    Ok(value)
}

/// Serializes a prefab to `uw-prefab/1` JSON.
pub fn prefab_to_json(prefab: &Prefab) -> Result<String, EditError> {
    if prefab.objects.len() > MAX_PREFAB_OBJECTS {
        return Err(EditError::new(
            "SCO-E-PREFAB-SIZE",
            format!(
                "prefab {} nesne; sınır {MAX_PREFAB_OBJECTS}",
                prefab.objects.len()
            ),
        ));
    }
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"format\": {},\n", json_escape(PREFAB_FORMAT)));
    out.push_str(&format!("  \"name\": {},\n", json_escape(&prefab.name)));
    out.push_str("  \"objects\": [\n");
    for (i, o) in prefab.objects.iter().enumerate() {
        out.push_str("    {\n");
        out.push_str(&format!("      \"typeRaw\": {},\n", o.type_raw));
        out.push_str(&format!("      \"id\": {},\n", o.id));
        out.push_str(&format!("      \"tagHex\": {},\n", json_escape(&hex_encode(&o.tag_raw))));
        out.push_str(&format!("      \"variation1\": {},\n", o.variation_1));
        out.push_str(&format!("      \"variation2\": {},\n", o.variation_2));
        out.push_str(&format!("      \"relPos\": {},\n", nums_f32(&o.rel_pos)?));
        out.push_str(&format!("      \"matrix\": {},\n", nums_f32(&o.matrix)?));
        match &o.scale {
            Some(s) => out.push_str(&format!("      \"scale\": {}\n", nums_f32(s)?)),
            None => out.push_str("      \"scale\": null\n"),
        }
        out.push_str("    }");
        if i + 1 < prefab.objects.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    if out.len() > MAX_PREFAB_BYTES {
        return Err(EditError::new(
            "SCO-E-PREFAB-SIZE",
            "prefab JSON boyut sınırını aşıyor",
        ));
    }
    Ok(out)
}

fn f32_field(v: &Json, what: &str) -> Result<f32, EditError> {
    let n = v.as_f64().ok_or_else(|| {
        EditError::new("SCO-E-PREFAB-FIELD", format!("prefab: '{what}' sayı değil"))
    })?;
    let f = n as f32;
    if !f.is_finite() || f.abs() > 1_000_000.0 {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            format!("prefab: '{what}' sonlu değil ya da sınır dışı"),
        ));
    }
    Ok(f)
}

fn u32_field(v: &Json, what: &str) -> Result<u32, EditError> {
    let n = v.as_f64().ok_or_else(|| {
        EditError::new("SCO-E-PREFAB-FIELD", format!("prefab: '{what}' sayı değil"))
    })?;
    if n < 0.0 || n > u32::MAX as f64 || n.fract() != 0.0 {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            format!("prefab: '{what}' u32 değil"),
        ));
    }
    Ok(n as u32)
}

fn f32_array<const N: usize>(v: &Json, what: &str) -> Result<[f32; N], EditError> {
    let arr = v.as_arr().ok_or_else(|| {
        EditError::new("SCO-E-PREFAB-FIELD", format!("prefab: '{what}' dizi değil"))
    })?;
    if arr.len() != N {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            format!("prefab: '{what}' {N} sayı olmalı"),
        ));
    }
    let mut out = [0f32; N];
    for (i, item) in arr.iter().enumerate() {
        out[i] = f32_field(item, what)?;
    }
    Ok(out)
}

/// Parses and validates a prefab JSON document.
pub fn prefab_from_json(text: &str) -> Result<Prefab, EditError> {
    let root = parse_json(text)?;
    let format = root
        .get("format")
        .and_then(Json::as_str)
        .ok_or_else(|| EditError::new("SCO-E-PREFAB-FIELD", "prefab: 'format' alanı yok"))?;
    if format != PREFAB_FORMAT {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            format!("prefab: desteklenmeyen biçim '{format}' (beklenen {PREFAB_FORMAT})"),
        ));
    }
    let name = root
        .get("name")
        .and_then(Json::as_str)
        .unwrap_or("prefab")
        .to_string();
    if name.chars().count() > 120 {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            "prefab: ad 120 karakteri aşıyor",
        ));
    }
    let arr = root
        .get("objects")
        .and_then(Json::as_arr)
        .ok_or_else(|| EditError::new("SCO-E-PREFAB-FIELD", "prefab: 'objects' dizisi yok"))?;
    if arr.is_empty() {
        return Err(EditError::new(
            "SCO-E-PREFAB-FIELD",
            "prefab: nesne listesi boş",
        ));
    }
    if arr.len() > MAX_PREFAB_OBJECTS {
        return Err(EditError::new(
            "SCO-E-PREFAB-SIZE",
            format!("prefab {} nesne; sınır {MAX_PREFAB_OBJECTS}", arr.len()),
        ));
    }
    let mut objects = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let get = |key: &str| {
            item.get(key).ok_or_else(|| {
                EditError::new(
                    "SCO-E-PREFAB-FIELD",
                    format!("prefab nesne #{i}: '{key}' alanı yok"),
                )
            })
        };
        let type_raw = u32_field(get("typeRaw")?, "typeRaw")?;
        let id = u32_field(get("id")?, "id")?;
        let tag_hex = get("tagHex")?.as_str().ok_or_else(|| {
            EditError::new("SCO-E-PREFAB-FIELD", "prefab: 'tagHex' metin değil")
        })?;
        if tag_hex.len() > 2_000_000 {
            return Err(EditError::new(
                "SCO-E-PREFAB-FIELD",
                "prefab: etiket çok uzun",
            ));
        }
        let tag_raw = hex_decode(tag_hex)?;
        let variation_1 = u32_field(get("variation1")?, "variation1")?;
        let variation_2 = u32_field(get("variation2")?, "variation2")?;
        let rel_pos = f32_array::<3>(get("relPos")?, "relPos")?;
        let matrix = f32_array::<9>(get("matrix")?, "matrix")?;
        let scale = match item.get("scale") {
            None | Some(Json::Null) => None,
            Some(v) => Some(f32_array::<3>(v, "scale")?),
        };
        if let Some(s) = scale {
            if s.iter().any(|v| v.abs() < 1e-4) {
                return Err(EditError::new(
                    "SCO-E-SCALE-ZERO",
                    format!("prefab nesne #{i}: ölçek bileşeni sıfır/çok küçük"),
                ));
            }
        }
        objects.push(PrefabObject {
            type_raw,
            id,
            tag_raw,
            variation_1,
            variation_2,
            rel_pos,
            matrix,
            scale,
        });
    }
    Ok(Prefab { name, objects })
}

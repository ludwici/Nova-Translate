//! Strict subset of Ruby Marshal 4.8 used by the Nova message dictionary.
//! No Ruby runtime or arbitrary object deserialization.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Symbol(String),
    Str(String),
    Array(Vec<Value>),
    Hash(Vec<(Value, Value)>),
}

type Result<T> = std::result::Result<T, String>;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    objects: Vec<Option<Value>>,
    symbols: Vec<String>,
    nodes: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let b = *self.data.get(self.pos).ok_or("Unexpected EOF")?;
        self.pos += 1;
        Ok(b)
    }
    fn int(&mut self) -> Result<i64> {
        let lead = self.byte()? as i8;
        match lead {
            0 => Ok(0),
            5..=127 => Ok(i64::from(lead) - 5),
            -128..=-5 => Ok(i64::from(lead) + 5),
            _ => {
                let mut n = if lead < 0 { -1i64 } else { 0 };
                for i in 0..lead.unsigned_abs() {
                    let shift = u32::from(i) * 8;
                    n = (n & !(255i64 << shift)) | (i64::from(self.byte()?) << shift);
                }
                Ok(n)
            }
        }
    }
    fn count(&mut self) -> Result<usize> {
        let n = usize::try_from(self.int()?).map_err(|_| "Negative length")?;
        if n > self.data.len() { return Err("Invalid length".into()); }
        Ok(n)
    }
    fn string(&mut self) -> Result<String> {
        let len = self.count()?;
        let end = self.pos.checked_add(len).ok_or("Length overflow")?;
        let bytes = self.data.get(self.pos..end).ok_or("Truncated string")?;
        self.pos = end;
        String::from_utf8(bytes.to_vec()).map_err(|_| "Non-UTF-8 string".into())
    }
    fn object(&mut self, tag: u8, depth: usize) -> Result<Value> {
        let index = self.objects.len();
        self.objects.push(None);
        let value = match tag {
            b'"' => Value::Str(self.string()?),
            b'[' => {
                let n = self.count()?;
                let mut a = Vec::with_capacity(n.min(100_000));
                for _ in 0..n { a.push(self.value(depth + 1)?); }
                Value::Array(a)
            }
            b'{' => {
                let n = self.count()?;
                let mut h = Vec::with_capacity(n.min(100_000));
                for _ in 0..n { h.push((self.value(depth + 1)?, self.value(depth + 1)?)); }
                Value::Hash(h)
            }
            _ => unreachable!(),
        };
        self.objects[index] = Some(value.clone());
        Ok(value)
    }
    fn value(&mut self, depth: usize) -> Result<Value> {
        self.nodes += 1;
        if depth > 64 || self.nodes > 1_000_000 { return Err("Marshal complexity limit".into()); }
        let tag = self.byte()?;
        match tag {
            b'0' => Ok(Value::Nil),
            b'T' => Ok(Value::Bool(true)),
            b'F' => Ok(Value::Bool(false)),
            b'i' => Ok(Value::Int(self.int()?)),
            b'"' | b'[' | b'{' => self.object(tag, depth),
            b':' => {
                let s = self.string()?;
                self.symbols.push(s.clone());
                Ok(Value::Symbol(s))
            }
            b';' => {
                let i = self.count()?;
                self.symbols.get(i).cloned().map(Value::Symbol).ok_or("Invalid symbol reference".into())
            }
            b'@' => {
                let i = self.count()?;
                // Nova shares strings, not collections. Reject collection links to avoid
                // recursive or exponentially expanded untrusted object graphs.
                match self.objects.get(i).and_then(Option::as_ref) {
                    Some(Value::Str(s)) => Ok(Value::Str(s.clone())),
                    _ => Err("Unsupported object reference".into()),
                }
            }
            b'I' => {
                let v = self.value(depth + 1)?;
                let n = self.count()?;
                if !matches!(&v, Value::Str(_)) { return Err("Unsupported instance variables".into()); }
                for _ in 0..n {
                    let k = self.value(depth + 1)?;
                    let val = self.value(depth + 1)?;
                    match (k, val) {
                        (Value::Symbol(s), Value::Bool(true)) if s == "E" => (),
                        (Value::Symbol(s), Value::Bool(false)) if s == "E" => {
                            if let Value::Str(ref t) = v { if !t.is_ascii() { return Err("Invalid ASCII string".into()); } }
                        }
                        _ => return Err("Unsupported string encoding metadata".into()),
                    }
                }
                Ok(v)
            }
            _ => Err(format!("Unsupported Marshal tag 0x{tag:02x} at {}", self.pos - 1)),
        }
    }
}

pub fn decode(data: &[u8]) -> Result<Value> {
    if data.len() > 16 * 1024 * 1024 || !data.starts_with(&[4, 8]) {
        return Err("Expected a Ruby Marshal 4.8 dictionary (max 16 MiB)".into());
    }
    let mut r = Reader { data, pos: 2, objects: Vec::new(), symbols: Vec::new(), nodes: 0 };
    let value = r.value(0)?;
    if r.pos != data.len() { return Err("Trailing Marshal data".into()); }
    Ok(value)
}

fn count(out: &mut Vec<u8>, n: usize) {
    if n == 0 { out.push(0); }
    else if n < 123 { out.push((n + 5) as u8); }
    else {
        let bytes = (n as u32).to_le_bytes();
        let size = bytes.iter().rposition(|&b| b != 0).unwrap() + 1;
        out.push(size as u8);
        out.extend_from_slice(&bytes[..size]);
    }
}

fn write(out: &mut Vec<u8>, v: &Value) -> Result<()> {
    match v {
        Value::Nil => out.push(b'0'),
        Value::Str(s) => {
            out.extend_from_slice(b"I\"");
            count(out, s.len());
            out.extend_from_slice(s.as_bytes());
            // One instance variable, :E => true (UTF-8). No reference table needed.
            out.extend_from_slice(&[6, b':', 6, b'E', b'T']);
        }
        Value::Array(a) => {
            out.push(b'['); count(out, a.len());
            for v in a { write(out, v)?; }
        }
        Value::Hash(h) => {
            out.push(b'{'); count(out, h.len());
            for (k, v) in h { write(out, k)?; write(out, v)?; }
        }
        _ => return Err("Unexpected dictionary value".into()),
    }
    Ok(())
}

pub fn encode(v: &Value) -> Result<Vec<u8>> {
    let mut out = vec![4, 8];
    write(&mut out, v)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ruby_string_symbol_and_object_links() {
        let input = b"\x04\x08[\x08I\"\x06a\x06:\x06ETI\"\x06b\x06;\x00T@\x06";
        let decoded = decode(input).unwrap();
        assert_eq!(decoded, Value::Array(vec![Value::Str("a".into()), Value::Str("b".into()), Value::Str("a".into())]));
        assert_eq!(decode(&encode(&decoded).unwrap()).unwrap(), decoded);
    }
    #[test]
    fn truncated_data_is_rejected() {
        assert!(decode(b"\x04\x08[\x07").is_err());
    }
}

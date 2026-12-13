//! Java unnamed compound NBT used by `world.set-block-entity-nbt`.
//!
//! Layout matches Pumpkin `Nbt::write_unnamed`: TAG_Compound, then payload
//! (no root name), TAG_End. Strings are CESU-8; ASCII JSON is identical.

const END: u8 = 0;
const STRING: u8 = 8;
const COMPOUND: u8 = 10;

/// Unnamed compound `{ id, <field> }`.
#[must_use]
pub fn write_be(id: &str, field: &str, json: &str) -> Vec<u8> {
    let mut o = Vec::new();
    o.push(COMPOUND);
    write_string_tag(&mut o, "id", id);
    write_string_tag(&mut o, field, json);
    o.push(END);
    o
}

/// Read `field` from unnamed or named compound. `None` if truncated.
#[must_use]
pub fn read_string_field(bytes: &[u8], field: &str) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0;
    if bytes[0] != COMPOUND {
        return None;
    }
    i += 1;
    if bytes.len() > 3 && bytes[1] == 0 && bytes[2] == 0 {
        i += 2;
    }
    let mut found = None;
    loop {
        let tag = *bytes.get(i)?;
        i += 1;
        if tag == END {
            break;
        }
        let (name, n) = read_java_string(&bytes[i..])?;
        i += n;
        match tag {
            STRING => {
                let (val, n) = read_java_string(&bytes[i..])?;
                i += n;
                if name == field {
                    found = Some(val);
                }
            }
            _ => {
                i = skip_payload(bytes, i, tag)?;
            }
        }
    }
    found
}

fn write_string_tag(o: &mut Vec<u8>, name: &str, value: &str) {
    o.push(STRING);
    write_java_string(o, name);
    write_java_string(o, value);
}

fn write_java_string(o: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let len = u16::try_from(b.len()).unwrap_or(u16::MAX);
    o.extend_from_slice(&len.to_be_bytes());
    o.extend_from_slice(&b[..len as usize]);
}

fn read_java_string(data: &[u8]) -> Option<(String, usize)> {
    if data.len() < 2 {
        return None;
    }
    let len = u16::from_be_bytes([data[0], data[1]]) as usize;
    if data.len() < 2 + len {
        return None;
    }
    let s = std::str::from_utf8(&data[2..2 + len]).ok()?;
    Some((s.to_string(), 2 + len))
}

fn skip_compound(bytes: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let tag = *bytes.get(i)?;
        i += 1;
        if tag == END {
            return Some(i);
        }
        let (_, n) = read_java_string(&bytes[i..])?;
        i += n;
        i = skip_payload(bytes, i, tag)?;
    }
}

fn read_len(bytes: &[u8], i: usize) -> Option<usize> {
    let b = bytes.get(i..i + 4)?;
    usize::try_from(i32::from_be_bytes([b[0], b[1], b[2], b[3]]).max(0)).ok()
}

fn skip_payload(bytes: &[u8], i: usize, tag: u8) -> Option<usize> {
    let end = match tag {
        1 => i + 1,
        2 => i + 2,
        3 | 5 => i + 4,
        4 | 6 => i + 8,
        7 => i + 4 + read_len(bytes, i)?,
        11 => i + 4 + read_len(bytes, i)?.checked_mul(4)?,
        12 => i + 4 + read_len(bytes, i)?.checked_mul(8)?,
        8 => {
            let (len, _) = {
                if bytes.len() < i + 2 {
                    return None;
                }
                let len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
                (len, 2)
            };
            i + 2 + len
        }
        9 => {
            let list_type = *bytes.get(i)?;
            let n = read_len(bytes, i + 1)?;
            let mut j = i + 5;
            for _ in 0..n {
                j = skip_payload(bytes, j, list_type)?;
            }
            j
        }
        10 => skip_compound(bytes, i)?,
        _ => return None,
    };
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_json_field() {
        let b = write_be("ironchests:iron_chest", "ChestData", r#"{"n":1}"#);
        assert_eq!(
            read_string_field(&b, "ChestData").as_deref(),
            Some(r#"{"n":1}"#)
        );
        assert_eq!(read_string_field(&b, "missing"), None);
    }
}

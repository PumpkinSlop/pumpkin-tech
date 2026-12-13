//! Untyped JSON IPC envelope matching `pumpkin_modkit::ipc` (`v` / `route` / `body`).
//!
//! jos and this crate cannot git-depend on private modkit; the envelope is the
//! published contract `modkit-core` (`modkit-energy.*` + `modkit-core.fluid.*`)
//! and `ironchests.inv.*` share.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

/// Envelope version.
pub const VERSION: u64 = 1;

/// Plugin id / metadata name of Iron Chests (inventory IPC).
pub const IRONCHESTS_PLUGIN: &str = "ironchests";

/// Encode a request.
pub fn encode_request(route: &str, body: &impl Serialize) -> Result<Vec<u8>, String> {
    let body = serde_json::to_value(body).map_err(|e| e.to_string())?;
    serde_json::to_vec(&json!({ "v": VERSION, "route": route, "body": body }))
        .map_err(|e| e.to_string())
}

/// Decode `{ "v", "ok" }` or `{ "v", "err" }`.
pub fn decode_ok<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if let Some(err) = v.get("err") {
        return Err(err.as_str().map_or_else(|| err.to_string(), str::to_owned));
    }
    let ok = v
        .get("ok")
        .cloned()
        .ok_or_else(|| "response has neither ok nor err".to_string())?;
    serde_json::from_value(ok).map_err(|e| e.to_string())
}

/// Encode `{ "v", "ok" }`.
pub fn encode_ok(ok: &impl Serialize) -> Result<Vec<u8>, String> {
    let ok = serde_json::to_value(ok).map_err(|e| e.to_string())?;
    serde_json::to_vec(&json!({ "v": VERSION, "ok": ok })).map_err(|e| e.to_string())
}

/// Encode `{ "v", "err" }`.
pub fn encode_err(err: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({ "v": VERSION, "err": err }))
        .unwrap_or_else(|_| b"{\"err\":\"encode\"}".to_vec())
}

/// Split a request into route + body.
pub fn decode_request(bytes: &[u8]) -> Result<(String, Value), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let route = v
        .get("route")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing route".to_string())?
        .to_string();
    let body = v.get("body").cloned().unwrap_or(Value::Null);
    Ok((route, body))
}

/// Inventory IPC request shared by peek / insert / extract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvAt {
    /// World UUID (hyphenated), same layout as energy `PosRef`.
    pub world: String,
    /// Block X.
    pub x: i32,
    /// Block Y.
    pub y: i32,
    /// Block Z.
    pub z: i32,
}

/// `ironchests.inv.insert`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvInsert {
    /// Location.
    pub at: InvAt,
    /// Item id.
    pub item: String,
    /// Count to insert.
    pub count: u8,
}

/// `ironchests.inv.extract`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvExtract {
    /// Location.
    pub at: InvAt,
    /// Specific item, or any if omitted.
    pub item: Option<String>,
    /// Max count.
    pub count: u8,
}

/// `ironchests.inv.peek` response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvPeek {
    /// True when a plugin chest exists here.
    pub present: bool,
    /// Slot count when present.
    pub size: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_round_trip() {
        let at = InvAt {
            world: "w".into(),
            x: 1,
            y: 2,
            z: 3,
        };
        let b = encode_request("ironchests.inv.peek", &at).unwrap();
        let s = String::from_utf8(b.clone()).unwrap();
        assert!(s.contains("ironchests.inv.peek"));
        assert!(s.contains("\"v\":1"));
        let (route, body) = decode_request(&b).unwrap();
        assert_eq!(route, "ironchests.inv.peek");
        let back: InvAt = serde_json::from_value(body).unwrap();
        assert_eq!(back, at);
        let ok = decode_ok::<i64>(br#"{"v":1,"ok":7}"#).unwrap();
        assert_eq!(ok, 7);
        assert!(decode_ok::<i64>(br#"{"v":1,"err":"nope"}"#).is_err());
    }
}

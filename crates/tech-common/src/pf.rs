//! Shared Pumpkin Flux via the `modkit-core` library plugin.
//!
//! Call names match `pumpkin_modkit::energy`: `create` / `get` / `give` / `take` /
//! `remove`. Transport is upstream IPC (`pumpkin:plugin/ipc`) so pumpkin-dynamics
//! (and any other generator) writes the same store energy pipes read.
//!
//! pumpkin-tech is public; PumpkinSlop/modkit is private, so this crate does not
//! git-depend on `pumpkin-modkit`. The JSON envelope is the published
//! `modkit-energy.*` contract (same as jack-o-storage `pf.rs`). The recipient
//! plugin id is [`PLUGIN_ID`] (`modkit-core`); route names stay `modkit-energy.*`.

use pumpkin_plugin_api::host::ipc;
use pumpkin_plugin_api::world::{BlockPos, World};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::ipc::VERSION;

/// Plugin id / metadata name of the shared library plugin (`modkit-core`).
///
/// Energy routes stay `modkit-energy.*`; this is the IPC recipient.
pub const PLUGIN_ID: &str = "modkit-core";

/// Pre-rename plugin id. Energy **routes** still use this prefix.
pub const LEGACY_PLUGIN_ID: &str = "modkit-energy";

/// Energy amount (Pumpkin Flux).
pub type Pf = i64;

/// A buffer description: what [`create`] sets and [`get`] returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Buffer {
    /// Energy currently stored.
    pub stored: Pf,
    /// Maximum energy stored.
    pub capacity: Pf,
    /// Most energy accepted per insert call (0 = not a receiver).
    pub max_insert: Pf,
    /// Most energy given per extract call (0 = cannot be drained by others).
    pub max_extract: Pf,
}

impl Buffer {
    /// A buffer of `capacity` with the given rates, initially empty.
    #[must_use]
    pub const fn new(capacity: Pf, max_insert: Pf, max_extract: Pf) -> Self {
        Self {
            stored: 0,
            capacity,
            max_insert,
            max_extract,
        }
    }

    /// Free space left.
    #[must_use]
    pub const fn room(&self) -> Pf {
        let r = self.capacity - self.stored;
        if r < 0 { 0 } else { r }
    }

    /// True when other blocks may push energy in.
    #[must_use]
    pub const fn is_receiver(&self) -> bool {
        self.max_insert > 0 && self.capacity > 0
    }

    /// How much an insert of `amount` would accept.
    #[must_use]
    pub fn accepts(&self, amount: Pf) -> Pf {
        amount.max(0).min(self.max_insert).min(self.room())
    }
}

/// World + block position shared by every energy IPC method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PosRef {
    world: String,
    x: i32,
    y: i32,
    z: i32,
}

impl PosRef {
    fn new(world: impl Into<String>, pos: BlockPos) -> Self {
        Self {
            world: world.into(),
            x: pos.x,
            y: pos.y,
            z: pos.z,
        }
    }
}

#[derive(Serialize)]
struct SetReq {
    at: PosRef,
    capacity: Pf,
    max_insert: Pf,
    max_extract: Pf,
}

#[derive(Serialize)]
struct AmountReq {
    at: PosRef,
    amount: Pf,
}

/// World UUID string used as the energy map key (must match pumpkin-dynamics / jos).
#[must_use]
pub fn world_id(world: &World) -> String {
    world.get_uuid().to_string()
}

/// Creates (or re-rates) the buffer at `at`.
pub async fn create(world: World, at: BlockPos, buffer: Buffer) -> Result<Buffer, String> {
    let id = world_id(&world);
    create_at(&id, at, buffer).await
}

/// Same as [`create`] when the world UUID is already known.
pub async fn create_at(world: &str, at: BlockPos, buffer: Buffer) -> Result<Buffer, String> {
    call(
        "modkit-energy.set",
        &SetReq {
            at: PosRef::new(world, at),
            capacity: buffer.capacity,
            max_insert: buffer.max_insert,
            max_extract: buffer.max_extract,
        },
    )
    .await
}

/// Buffer at `at`, if any.
#[must_use]
pub async fn get(world: World, at: BlockPos) -> Option<Buffer> {
    let id = world_id(&world);
    get_at(&id, at).await
}

/// Same as [`get`] when the world UUID is already known.
#[must_use]
pub async fn get_at(world: &str, at: BlockPos) -> Option<Buffer> {
    call::<Option<Buffer>>("modkit-energy.get", &PosRef::new(world, at))
        .await
        .ok()
        .flatten()
}

/// Adds PF; returns what fitted.
pub async fn give(world: World, at: BlockPos, amount: i64) -> i64 {
    let id = world_id(&world);
    give_at(&id, at, amount).await
}

/// [`give`] with a world UUID.
pub async fn give_at(world: &str, at: BlockPos, amount: i64) -> i64 {
    call::<Pf>(
        "modkit-energy.insert",
        &AmountReq {
            at: PosRef::new(world, at),
            amount,
        },
    )
    .await
    .unwrap_or(0)
}

/// Takes PF; returns what was taken.
pub async fn take(world: World, at: BlockPos, amount: i64) -> i64 {
    let id = world_id(&world);
    take_at(&id, at, amount).await
}

/// [`take`] with a world UUID.
pub async fn take_at(world: &str, at: BlockPos, amount: i64) -> i64 {
    call::<Pf>(
        "modkit-energy.extract",
        &AmountReq {
            at: PosRef::new(world, at),
            amount,
        },
    )
    .await
    .unwrap_or(0)
}

/// Drops the buffer (call on break). `modkit-core` also cleans up on break.
pub async fn remove(world: World, at: BlockPos) {
    let id = world_id(&world);
    let _: Result<bool, _> = call("modkit-energy.remove", &PosRef::new(id, at)).await;
}

fn encode_request(route: &str, body: &impl Serialize) -> Result<Vec<u8>, String> {
    let body = serde_json::to_value(body).map_err(|e| e.to_string())?;
    serde_json::to_vec(&json!({ "v": VERSION, "route": route, "body": body }))
        .map_err(|e| e.to_string())
}

fn decode_ok<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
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

async fn call<T: DeserializeOwned>(route: &str, body: &impl Serialize) -> Result<T, String> {
    let bytes = encode_request(route, body)?;
    match ipc::send_ipc_message(PLUGIN_ID.to_string(), bytes).await {
        Ok(Ok(resp)) => decode_ok(&resp),
        Ok(Err(e)) => Err(e),
        Err(()) => Err(format!("could not reach plugin '{PLUGIN_ID}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_plugin_api::world::BlockPos;

    #[test]
    fn envelope_matches_modkit_energy_contract() {
        let at = PosRef::new("w", BlockPos { x: 0, y: 0, z: 0 });
        let b = encode_request("modkit-energy.get", &at).unwrap();
        let s = String::from_utf8(b).unwrap();
        assert_eq!(PLUGIN_ID, "modkit-core");
        assert_eq!(LEGACY_PLUGIN_ID, "modkit-energy");
        assert!(s.contains("modkit-energy.get"));
        assert!(s.contains("\"v\":1"));
        let ok = decode_ok::<i64>(br#"{"v":1,"ok":7}"#).unwrap();
        assert_eq!(ok, 7);
        assert!(decode_ok::<i64>(br#"{"v":1,"err":"nope"}"#).is_err());
        let buf = Buffer::new(100, 20, 10);
        assert!(buf.is_receiver());
        assert_eq!(buf.accepts(50), 20);
    }
}

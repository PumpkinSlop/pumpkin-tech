//! Shared millibucket tanks via `modkit-core` (`modkit-core.fluid.*` IPC).
//!
//! pumpkin-tech is public; PumpkinSlop/modkit is private, so this crate copies
//! the published client. IPC failures are `Err` — never mapped to `0` / empty,
//! so a missing `modkit-core` plugin is distinct from an empty or full tank.

use pumpkin_plugin_api::host::ipc;
use pumpkin_plugin_api::world::{BlockPos, World};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::ipc::{decode_ok, encode_request};
use crate::pf::{PLUGIN_ID, world_id};

/// Fluid amount in millibuckets (mB).
pub type MilliBuckets = i64;

/// One bucket in millibuckets.
pub const BUCKET_MB: MilliBuckets = 1000;

/// A tank at a block: one fluid id, an amount, and a capacity.
///
/// Empty tanks have `amount == 0` and `fluid` empty.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Tank {
    /// Namespaced fluid id. Empty string when the tank is empty.
    #[serde(default)]
    pub fluid: String,
    /// Currently stored millibuckets.
    pub amount: MilliBuckets,
    /// Maximum millibuckets.
    pub capacity: MilliBuckets,
}

impl Tank {
    /// Empty tank of `capacity`.
    #[must_use]
    pub const fn new(capacity: MilliBuckets) -> Self {
        Self {
            fluid: String::new(),
            amount: 0,
            capacity,
        }
    }

    /// Free space left.
    #[must_use]
    pub const fn room(&self) -> MilliBuckets {
        let r = self.capacity - self.amount;
        if r < 0 { 0 } else { r }
    }

    /// True when nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.amount <= 0 || self.fluid.is_empty()
    }

    /// How much of `fluid` an insert of `amount` would accept (no mixing).
    #[must_use]
    pub fn accepts(&self, fluid: &str, amount: MilliBuckets) -> MilliBuckets {
        if fluid.is_empty() || amount <= 0 {
            return 0;
        }
        if !self.is_empty() && self.fluid != fluid {
            return 0;
        }
        amount.min(self.room())
    }

    /// Inserts `amount` of `fluid`. Returns what was accepted.
    pub fn insert(&mut self, fluid: &str, amount: MilliBuckets) -> MilliBuckets {
        let a = self.accepts(fluid, amount);
        if a > 0 {
            if self.is_empty() {
                self.fluid = fluid.to_owned();
            }
            self.amount += a;
        }
        a
    }

    /// Extracts up to `amount`. `filter` restricts to that fluid id (`None` = any).
    pub fn extract(
        &mut self,
        filter: Option<&str>,
        amount: MilliBuckets,
    ) -> (String, MilliBuckets) {
        if self.is_empty() || amount <= 0 {
            return (String::new(), 0);
        }
        if let Some(f) = filter
            && self.fluid != f
        {
            return (String::new(), 0);
        }
        let taken = amount.min(self.amount);
        let fluid = self.fluid.clone();
        self.amount -= taken;
        if self.amount <= 0 {
            self.amount = 0;
            self.fluid.clear();
        }
        (fluid, taken)
    }
}

/// World + block position shared by every fluid IPC method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PosRef {
    /// World UUID (hyphenated).
    pub world: String,
    /// Block X.
    pub x: i32,
    /// Block Y.
    pub y: i32,
    /// Block Z.
    pub z: i32,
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
    capacity: MilliBuckets,
}

/// Response for `modkit-core.fluid.set`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetResp {
    /// Tank after the update.
    pub tank: Tank,
    /// Amount clamped away when shrinking capacity.
    pub overflow: MilliBuckets,
}

#[derive(Serialize)]
struct InsertReq<'a> {
    at: PosRef,
    fluid: &'a str,
    amount: MilliBuckets,
    simulate: bool,
}

#[derive(Serialize)]
struct ExtractReq<'a> {
    at: PosRef,
    fluid: Option<&'a str>,
    amount: MilliBuckets,
    simulate: bool,
}

/// What an extract moved (or would move, when simulating).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FluidMove {
    /// Fluid id. Empty when nothing was taken.
    #[serde(default)]
    pub fluid: String,
    /// Millibuckets taken.
    pub amount: MilliBuckets,
}

/// One neighbour of a [`neighbours`] query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeighbourTank {
    /// Neighbour position.
    pub at: PosRef,
    /// Tank there.
    pub tank: Tank,
}

/// Creates (or re-capacities) the tank at `at`.
pub async fn create(world: World, at: BlockPos, capacity: MilliBuckets) -> Result<SetResp, String> {
    let id = world_id(&world);
    create_at(&id, at, capacity).await
}

/// Same as [`create`] when the world UUID is already known.
pub async fn create_at(
    world: &str,
    at: BlockPos,
    capacity: MilliBuckets,
) -> Result<SetResp, String> {
    call(
        "modkit-core.fluid.set",
        &SetReq {
            at: PosRef::new(world, at),
            capacity,
        },
    )
    .await
}

/// Tank at `at`, if any. `Err` if IPC fails (core missing / transport).
pub async fn get(world: World, at: BlockPos) -> Result<Option<Tank>, String> {
    let id = world_id(&world);
    get_at(&id, at).await
}

/// Same as [`get`] when the world UUID is already known.
pub async fn get_at(world: &str, at: BlockPos) -> Result<Option<Tank>, String> {
    call("modkit-core.fluid.get", &PosRef::new(world, at)).await
}

/// Inserts `amount` mB of `fluid`. `simulate` reports without mutating. Returns accepted mB.
pub async fn insert(
    world: World,
    at: BlockPos,
    fluid: &str,
    amount: MilliBuckets,
    simulate: bool,
) -> Result<MilliBuckets, String> {
    let id = world_id(&world);
    insert_at(&id, at, fluid, amount, simulate).await
}

/// [`insert`] with a world UUID.
pub async fn insert_at(
    world: &str,
    at: BlockPos,
    fluid: &str,
    amount: MilliBuckets,
    simulate: bool,
) -> Result<MilliBuckets, String> {
    call(
        "modkit-core.fluid.insert",
        &InsertReq {
            at: PosRef::new(world, at),
            fluid,
            amount,
            simulate,
        },
    )
    .await
}

/// Extracts up to `amount` mB. `fluid` filters (`None` = any). `simulate` reports without mutating.
pub async fn extract(
    world: World,
    at: BlockPos,
    fluid: Option<&str>,
    amount: MilliBuckets,
    simulate: bool,
) -> Result<FluidMove, String> {
    let id = world_id(&world);
    extract_at(&id, at, fluid, amount, simulate).await
}

/// [`extract`] with a world UUID.
pub async fn extract_at(
    world: &str,
    at: BlockPos,
    fluid: Option<&str>,
    amount: MilliBuckets,
    simulate: bool,
) -> Result<FluidMove, String> {
    call(
        "modkit-core.fluid.extract",
        &ExtractReq {
            at: PosRef::new(world, at),
            fluid,
            amount,
            simulate,
        },
    )
    .await
}

/// Drops the tank at `at`. `true` if a tank was present.
pub async fn remove(world: World, at: BlockPos) -> Result<bool, String> {
    let id = world_id(&world);
    remove_at(&id, at).await
}

/// [`remove`] with a world UUID.
pub async fn remove_at(world: &str, at: BlockPos) -> Result<bool, String> {
    call("modkit-core.fluid.remove", &PosRef::new(world, at)).await
}

/// Neighbour tanks of `at`.
pub async fn neighbours(world: World, at: BlockPos) -> Result<Vec<NeighbourTank>, String> {
    let id = world_id(&world);
    neighbours_at(&id, at).await
}

/// [`neighbours`] with a world UUID.
pub async fn neighbours_at(world: &str, at: BlockPos) -> Result<Vec<NeighbourTank>, String> {
    call("modkit-core.fluid.neighbours", &PosRef::new(world, at)).await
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
    use crate::fluid::{LAVA, WATER};
    use pumpkin_plugin_api::world::BlockPos;

    #[test]
    fn envelope_matches_modkit_core_fluid_contract() {
        let at = PosRef::new("w", BlockPos { x: 0, y: 0, z: 0 });
        let b = encode_request("modkit-core.fluid.get", &at).unwrap();
        let s = String::from_utf8(b).unwrap();
        assert!(s.contains("modkit-core.fluid.get"));
        assert!(s.contains("\"v\":1"));
        assert_eq!(PLUGIN_ID, "modkit-core");
        let insert = encode_request(
            "modkit-core.fluid.insert",
            &InsertReq {
                at: at.clone(),
                fluid: WATER,
                amount: 500,
                simulate: true,
            },
        )
        .unwrap();
        let s = String::from_utf8(insert).unwrap();
        assert!(s.contains("modkit-core.fluid.insert"));
        assert!(s.contains("\"simulate\":true"));
        let extract = encode_request(
            "modkit-core.fluid.extract",
            &ExtractReq {
                at,
                fluid: Some(WATER),
                amount: 200,
                simulate: false,
            },
        )
        .unwrap();
        let s = String::from_utf8(extract).unwrap();
        assert!(s.contains("modkit-core.fluid.extract"));
        let mv = decode_ok::<FluidMove>(br#"{"v":1,"ok":{"fluid":"minecraft:water","amount":7}}"#)
            .unwrap();
        assert_eq!(mv.amount, 7);
        assert!(decode_ok::<i64>(br#"{"v":1,"err":"nope"}"#).is_err());
    }

    #[test]
    fn insert_extract_and_mix() {
        let mut t = Tank::new(2000);
        assert_eq!(t.insert(WATER, 1500), 1500);
        assert_eq!(t.insert(LAVA, 100), 0);
        assert_eq!(t.insert(WATER, 1000), 500);
        assert_eq!(t.amount, 2000);
        let (f, n) = t.extract(Some(LAVA), 100);
        assert_eq!(n, 0);
        assert!(f.is_empty());
        let (f, n) = t.extract(Some(WATER), 500);
        assert_eq!(f, WATER);
        assert_eq!(n, 500);
        let (f, n) = t.extract(None, 10_000);
        assert_eq!(f, WATER);
        assert_eq!(n, 1500);
        assert!(t.is_empty());
        assert!(t.fluid.is_empty());
    }

    #[test]
    fn accepts_plugin_fluid() {
        let mut t = Tank::new(1000);
        assert_eq!(t.accepts("pumpkin_dynamics:creosote", 1000), 1000);
        assert_eq!(t.insert("pumpkin_dynamics:creosote", 250), 250);
        assert_eq!(t.fluid, "pumpkin_dynamics:creosote");
        assert_eq!(t.insert(WATER, 10), 0);
    }
}

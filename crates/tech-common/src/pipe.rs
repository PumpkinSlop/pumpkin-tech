//! Pipez-style pipe networks: kinds, per-side modes, cached graphs.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::filter::FilterMode;
use crate::pos::{PosKey, SIDES};

/// Plugin namespace.
pub const NAMESPACE: &str = "pipez";
/// NBT field for pipe JSON.
pub const NBT_FIELD: &str = "PipeData";

/// Pipe kind. Registration order of the three blocks is this enum order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PipeKind {
    /// Item pipes.
    Item,
    /// Fluid pipes (cauldrons + `modkit-core` tanks).
    Fluid,
    /// Energy (PF) pipes.
    Energy,
}

impl PipeKind {
    /// All kinds in **block registration order**. Do not reorder.
    pub const ALL: [Self; 3] = [Self::Item, Self::Fluid, Self::Energy];

    /// Path after `pipez:`.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Item => "item_pipe",
            Self::Fluid => "fluid_pipe",
            Self::Energy => "energy_pipe",
        }
    }

    /// Namespaced id.
    #[must_use]
    pub const fn block_id(self) -> &'static str {
        match self {
            Self::Item => "pipez:item_pipe",
            Self::Fluid => "pipez:fluid_pipe",
            Self::Energy => "pipez:energy_pipe",
        }
    }

    /// Display name.
    #[must_use]
    pub const fn display(self) -> &'static str {
        match self {
            Self::Item => "Item Pipe",
            Self::Fluid => "Fluid Pipe",
            Self::Energy => "Energy Pipe",
        }
    }

    /// RGB.
    #[must_use]
    pub const fn color(self) -> [u8; 3] {
        match self {
            Self::Item => [0xC8, 0xA0, 0x48],
            Self::Fluid => [0x3A, 0x7A, 0xC8],
            Self::Energy => [0xE0, 0x40, 0x38],
        }
    }

    /// Parse path or id.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        let path = id.strip_prefix("pipez:").unwrap_or(id);
        Self::ALL.iter().copied().find(|k| k.path() == path)
    }
}

/// Per-side connection mode (block-entity, not block state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SideMode {
    /// No connection; items/fluid/energy do not pass.
    Disabled,
    /// Connected to other pipes; inventories on this side are insert targets.
    #[default]
    Connected,
    /// Pull from the neighbour inventory / buffer / cauldron.
    Extract,
    /// Push into the neighbour only (do not pull).
    Insert,
}

impl SideMode {
    /// Cycle order used by the wrench.
    pub const ALL: [Self; 4] = [Self::Disabled, Self::Connected, Self::Extract, Self::Insert];

    /// Next mode.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Disabled => Self::Connected,
            Self::Connected => Self::Extract,
            Self::Extract => Self::Insert,
            Self::Insert => Self::Disabled,
        }
    }

    /// True when this side joins the pipe graph.
    #[must_use]
    pub const fn connects(self) -> bool {
        !matches!(self, Self::Disabled)
    }

    /// Token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Connected => "connected",
            Self::Extract => "extract",
            Self::Insert => "insert",
        }
    }

    /// Parse; unknown → connected.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s {
            "disabled" => Self::Disabled,
            "extract" => Self::Extract,
            "insert" => Self::Insert,
            _ => Self::Connected,
        }
    }
}

/// Pipez redstone control for extracting pipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RedstoneMode {
    /// Always extract.
    Ignore,
    /// Extract only when **not** powered (Pipez default).
    #[default]
    OffWhenPowered,
    /// Extract only when powered.
    OnWhenPowered,
}

impl RedstoneMode {
    /// Cycle Ignore → Off when powered → On when powered.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Ignore => Self::OffWhenPowered,
            Self::OffWhenPowered => Self::OnWhenPowered,
            Self::OnWhenPowered => Self::Ignore,
        }
    }

    /// Stable token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ignore => "ignore",
            Self::OffWhenPowered => "off_when_powered",
            Self::OnWhenPowered => "on_when_powered",
        }
    }

    /// GUI label.
    #[must_use]
    pub const fn display(self) -> &'static str {
        match self {
            Self::Ignore => "Redstone: Ignore",
            Self::OffWhenPowered => "Redstone: Off when powered",
            Self::OnWhenPowered => "Redstone: On when powered",
        }
    }

    /// Parse [`Self::as_str`]; unknown / empty → Off when powered.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s {
            "ignore" => Self::Ignore,
            "on_when_powered" | "on" => Self::OnWhenPowered,
            _ => Self::OffWhenPowered,
        }
    }

    /// Whether this extracting pipe may pull this tick.
    #[must_use]
    pub const fn allows_extract(self, powered: bool) -> bool {
        match self {
            Self::Ignore => true,
            Self::OffWhenPowered => !powered,
            Self::OnWhenPowered => powered,
        }
    }
}

/// One pipe's configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipeNode {
    /// Kind.
    pub kind: PipeKind,
    /// Six sides in [`crate::pos::SIDES`] order.
    pub modes: [SideMode; 6],
    /// Filter ghost slots (item/fluid id).
    pub filters: Vec<Option<String>>,
    /// Allow vs block.
    pub filter_mode: FilterMode,
    /// Speed upgrades installed (0..=3).
    pub speed: u8,
    /// Stack upgrade (item pipes): move whole stacks.
    pub stack: u8,
    /// Energy upgrade: higher PF/t.
    pub energy: u8,
    /// Fluid currently in this pipe (leader tank).
    pub fluid_id: Option<String>,
    /// Millibuckets in [`Self::fluid_id`].
    pub fluid_mb: i64,
    /// Redstone control (extract sides).
    #[serde(default)]
    pub redstone: RedstoneMode,
}

impl PipeNode {
    /// Default connected pipe.
    #[must_use]
    pub fn new(kind: PipeKind) -> Self {
        Self {
            kind,
            modes: [SideMode::Connected; 6],
            filters: vec![None; 9],
            filter_mode: FilterMode::Block,
            speed: 0,
            stack: 0,
            energy: 0,
            fluid_id: None,
            fluid_mb: 0,
            redstone: RedstoneMode::OffWhenPowered,
        }
    }

    /// Room left in the 4-bucket in-pipe tank.
    #[must_use]
    pub fn fluid_room(&self) -> i64 {
        (crate::fluid::PIPE_TANK_MB - self.fluid_mb).max(0)
    }

    /// Items moved per extract per tick.
    #[must_use]
    pub fn item_rate(&self) -> u8 {
        let n = 1u8 << self.speed.min(3);
        if self.stack > 0 {
            n.saturating_mul(64)
        } else {
            n
        }
    }

    /// PF moved per extract per tick.
    #[must_use]
    pub fn energy_rate(&self) -> i64 {
        let base = 40i64 << self.speed.min(3);
        if self.energy > 0 { base * 4 } else { base }
    }

    /// Fluid mB per extract per tick (one water-cauldron level at speed 0).
    #[must_use]
    pub fn fluid_rate(&self) -> i64 {
        crate::fluid::WATER_LEVEL_MB << self.speed.min(3)
    }
}

/// An extract or insert endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Pipe position.
    pub pipe: PosKey,
    /// Side index.
    pub side: usize,
    /// Neighbour position.
    pub neighbor: PosKey,
}

/// Cached connected component. Rebuilt on place/break/wrench, not every tick.
#[derive(Debug, Clone)]
pub struct Network {
    /// Kind.
    pub kind: PipeKind,
    /// Pipes in this component (sorted; `[0]` is the tick leader).
    pub pipes: Vec<PosKey>,
    /// Extract endpoints.
    pub extracts: Vec<Endpoint>,
    /// Insert endpoints (Connected or Insert facing a neighbour).
    pub inserts: Vec<Endpoint>,
    /// Round-robin cursor for insert distribution.
    pub rr: usize,
    /// BFS from the leader at last rebuild. Fluid ticks reuse this instead of
    /// walking the graph again.
    pub walk: Vec<PosKey>,
}

impl Network {
    /// True if `pos` is the cheap tick leader (do not scan every pipe).
    #[must_use]
    pub fn is_leader(&self, pos: &PosKey) -> bool {
        self.pipes.first() == Some(pos)
    }

    /// Fluid spread/room order: cached BFS, or sorted members if walk is empty.
    #[must_use]
    pub fn fluid_walk(&self) -> &[PosKey] {
        if self.walk.is_empty() {
            &self.pipes
        } else {
            &self.walk
        }
    }
}

/// Rebuild all networks from the live pipe map. Same-kind pipes join across
/// non-Disabled sides. Endpoints are the Extract / Insert|Connected sides.
#[must_use]
pub fn rebuild(nodes: &HashMap<PosKey, PipeNode>) -> Vec<Network> {
    let mut seen: HashSet<PosKey> = HashSet::new();
    let mut out = Vec::new();
    let mut keys: Vec<_> = nodes.keys().cloned().collect();
    keys.sort_by(|a, b| {
        a.world
            .cmp(&b.world)
            .then(a.x.cmp(&b.x))
            .then(a.y.cmp(&b.y))
            .then(a.z.cmp(&b.z))
    });
    for start in keys {
        if !seen.insert(start.clone()) {
            continue;
        }
        let Some(root) = nodes.get(&start) else {
            continue;
        };
        let kind = root.kind;
        let mut q = VecDeque::from([start.clone()]);
        let mut members = vec![start.clone()];
        while let Some(cur) = q.pop_front() {
            let Some(node) = nodes.get(&cur) else {
                continue;
            };
            if node.kind != kind {
                continue;
            }
            for (side, mode) in node.modes.iter().enumerate() {
                if !mode.connects() {
                    continue;
                }
                let npos = cur.neighbour(side);
                let Some(other) = nodes.get(&npos) else {
                    continue;
                };
                if other.kind != kind {
                    continue;
                }
                let back = PosKey::opposite(side);
                if !other.modes[back].connects() {
                    continue;
                }
                if seen.insert(npos.clone()) {
                    members.push(npos.clone());
                    q.push_back(npos);
                }
            }
        }
        // Rebuild BFS already starts at the min PosKey (the leader). Keep that
        // order as the fluid walk before sorting members for the leader slot.
        let walk = if kind == PipeKind::Fluid {
            members.clone()
        } else {
            Vec::new()
        };
        members.sort_by(|a, b| {
            a.world
                .cmp(&b.world)
                .then(a.x.cmp(&b.x))
                .then(a.y.cmp(&b.y))
                .then(a.z.cmp(&b.z))
        });
        let mut extracts = Vec::new();
        let mut inserts = Vec::new();
        for p in &members {
            let Some(node) = nodes.get(p) else {
                continue;
            };
            for (side, mode) in node.modes.iter().enumerate() {
                let npos = p.neighbour(side);
                if nodes.contains_key(&npos) {
                    continue;
                }
                match *mode {
                    SideMode::Extract => extracts.push(Endpoint {
                        pipe: p.clone(),
                        side,
                        neighbor: npos,
                    }),
                    SideMode::Insert | SideMode::Connected => inserts.push(Endpoint {
                        pipe: p.clone(),
                        side,
                        neighbor: npos,
                    }),
                    SideMode::Disabled => {}
                }
            }
        }
        out.push(Network {
            kind,
            pipes: members,
            extracts,
            inserts,
            rr: 0,
            walk,
        });
    }
    out
}

/// Spread mb of fid over pipes (in order), filling each compatible pipe up to
/// [`crate::fluid::PIPE_TANK_MB`]. Never exceeds the cap. Returns mB that
/// found no compatible room (caller reverses into the source or holds pending).
fn spread_fluid(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pipes: &[PosKey],
    fid: &str,
    mb: i64,
) -> i64 {
    let compatible = |n: &PipeNode| {
        n.kind == PipeKind::Fluid && n.fluid_id.as_deref().is_none_or(|id| id == fid)
    };
    let mut left = mb.max(0);
    for k in pipes {
        if left == 0 {
            break;
        }
        let Some(node) = nodes.get_mut(k) else {
            continue;
        };
        if !compatible(node) {
            continue;
        }
        let put = node.fluid_room().min(left);
        if put > 0 {
            if node.fluid_id.is_none() {
                node.fluid_id = Some(fid.to_string());
            }
            node.fluid_mb += put;
            left -= put;
        }
    }
    left
}

/// Fluid pipes connected to removed across an enabled side of removed and an
/// enabled facing side of the neighbour (removed is no longer in nodes).
fn connected_neighbours(
    nodes: &HashMap<PosKey, PipeNode>,
    removed: &PosKey,
    node: &PipeNode,
) -> Vec<PosKey> {
    let mut out = Vec::new();
    for (side, mode) in node.modes.iter().enumerate() {
        if !mode.connects() {
            continue;
        }
        let npos = removed.neighbour(side);
        if nodes.get(&npos).is_some_and(|n| {
            n.kind == PipeKind::Fluid && n.modes[PosKey::opposite(side)].connects()
        }) {
            out.push(npos);
        }
    }
    out
}

/// Move the broken pipe's tank into the network(s) it was connected to.
/// Only neighbours joined through enabled sides on both ends count, and the
/// fluid is spread over the whole connected network without exceeding the
/// 4000 mB cap. Fluid goes to pending when connected pipes exist but none can
/// take it (other fluid or full). It is dropped only when the broken pipe was
/// the last pipe of its network.
pub fn salvage_fluid(
    nodes: &mut HashMap<PosKey, PipeNode>,
    removed: &PosKey,
    node: &PipeNode,
    pending: &mut Vec<PendingFluid>,
) {
    if node.kind != PipeKind::Fluid || node.fluid_mb <= 0 {
        return;
    }
    let Some(fid) = node.fluid_id.clone() else {
        return;
    };
    let seeds = connected_neighbours(nodes, removed, node);
    if seeds.is_empty() {
        return;
    }
    let mut members: Vec<PosKey> = Vec::new();
    let mut seen: HashSet<PosKey> = HashSet::new();
    for s in &seeds {
        for k in connected_fluid_pipes(nodes, s) {
            if seen.insert(k.clone()) {
                members.push(k);
            }
        }
    }
    let left = spread_fluid(nodes, &members, &fid, node.fluid_mb);
    if left > 0 {
        pending.push(PendingFluid {
            members,
            fluid: fid,
            mb: left,
        });
    }
}

/// Fluid pipes in the network connected to origin, breadth-first (origin and its
/// neighbours first). If origin is no longer a fluid pipe (its leader was broken)
/// the search starts from every adjacent fluid pipe that was connected to it, so
/// fluid never homes into an unrelated network.
#[must_use]
pub fn connected_fluid_pipes(nodes: &HashMap<PosKey, PipeNode>, origin: &PosKey) -> Vec<PosKey> {
    let is_fluid = |k: &PosKey| nodes.get(k).is_some_and(|n| n.kind == PipeKind::Fluid);
    let mut seeds: Vec<PosKey> = Vec::new();
    if is_fluid(origin) {
        seeds.push(origin.clone());
    } else {
        for side in 0..6 {
            let npos = origin.neighbour(side);
            if nodes.get(&npos).is_some_and(|n| {
                n.kind == PipeKind::Fluid && n.modes[PosKey::opposite(side)].connects()
            }) {
                seeds.push(npos);
            }
        }
    }
    let mut seen: HashSet<PosKey> = seeds.iter().cloned().collect();
    let mut order = seeds.clone();
    let mut q: VecDeque<PosKey> = seeds.into();
    while let Some(cur) = q.pop_front() {
        let Some(node) = nodes.get(&cur) else {
            continue;
        };
        for (side, mode) in node.modes.iter().enumerate() {
            if !mode.connects() {
                continue;
            }
            let npos = cur.neighbour(side);
            let Some(other) = nodes.get(&npos) else {
                continue;
            };
            if other.kind != PipeKind::Fluid || !other.modes[PosKey::opposite(side)].connects() {
                continue;
            }
            if seen.insert(npos.clone()) {
                order.push(npos.clone());
                q.push_back(npos);
            }
        }
    }
    order
}

/// Fluid id stored on `pipes` (first non-empty tank).
#[must_use]
pub fn network_fluid_id_in<'a>(
    nodes: &'a HashMap<PosKey, PipeNode>,
    pipes: &[PosKey],
) -> Option<&'a str> {
    for k in pipes {
        if let Some(id) = nodes.get(k).and_then(|n| n.fluid_id.as_deref()) {
            return Some(id);
        }
    }
    None
}

/// Fluid id stored in the network connected to preferred.
#[must_use]
pub fn network_fluid_id(nodes: &HashMap<PosKey, PipeNode>, preferred: &PosKey) -> Option<String> {
    network_fluid_id_in(nodes, &connected_fluid_pipes(nodes, preferred)).map(str::to_string)
}

/// Free mB for `fid` on `pipes`. `0` if the network already holds another fluid.
#[must_use]
pub fn network_room_for(nodes: &HashMap<PosKey, PipeNode>, pipes: &[PosKey], fid: &str) -> i64 {
    if pipes.is_empty() {
        return 0;
    }
    if network_fluid_id_in(nodes, pipes).is_some_and(|id| id != fid) {
        return 0;
    }
    let mut room = 0i64;
    for k in pipes {
        let Some(n) = nodes.get(k) else {
            continue;
        };
        if n.kind != PipeKind::Fluid {
            continue;
        }
        if n.fluid_id.as_deref().is_none_or(|id| id == fid) {
            room += n.fluid_room();
        }
    }
    room
}

/// Free mB on `pipes` for whatever fluid they already hold (or any, if empty).
#[must_use]
pub fn network_room(nodes: &HashMap<PosKey, PipeNode>, pipes: &[PosKey]) -> i64 {
    match network_fluid_id_in(nodes, pipes) {
        Some(id) => network_room_for(nodes, pipes, id),
        None => pipes
            .iter()
            .map(|k| {
                nodes
                    .get(k)
                    .filter(|n| n.kind == PipeKind::Fluid)
                    .map_or(0, PipeNode::fluid_room)
            })
            .sum(),
    }
}

/// Place extracted fluid onto `pipes` without exceeding the 4000 mB cap.
#[must_use]
pub fn home_extracted_fluid_in(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pipes: &[PosKey],
    fid: &str,
    amount: i64,
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    spread_fluid(nodes, pipes, fid, amount)
}

/// Place extracted fluid into the network connected to preferred (preferred
/// first), spread over compatible pipes without exceeding the 4000 mB cap.
/// Never leaves that network and never mixes fluids. Returns mB that could not
/// be stored (caller must reverse the extract or hold it as pending).
#[must_use]
pub fn home_extracted_fluid(
    nodes: &mut HashMap<PosKey, PipeNode>,
    preferred: &PosKey,
    fid: &str,
    amount: i64,
) -> i64 {
    let pipes = connected_fluid_pipes(nodes, preferred);
    home_extracted_fluid_in(nodes, &pipes, fid, amount)
}

/// Reserve `amount` mB of `fid` from `pipes` (order given).
#[must_use]
pub fn reserve_insert_fluid_in(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pipes: &[PosKey],
    fid: &str,
    amount: i64,
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let mut got = 0i64;
    for k in pipes {
        if got >= amount {
            break;
        }
        let Some(node) = nodes.get_mut(k) else {
            continue;
        };
        if node.fluid_id.as_deref() != Some(fid) {
            continue;
        }
        let take = (amount - got).min(node.fluid_mb);
        node.fluid_mb -= take;
        if node.fluid_mb == 0 {
            node.fluid_id = None;
        }
        got += take;
    }
    got
}

/// Take amount mB of fid off preferred, then the rest of its network. Returns
/// how much was reserved. Call before an insert IPC; refund unused mB with
/// home_extracted_fluid.
#[must_use]
pub fn reserve_insert_fluid(
    nodes: &mut HashMap<PosKey, PipeNode>,
    preferred: &PosKey,
    fid: &str,
    amount: i64,
) -> i64 {
    let pipes = connected_fluid_pipes(nodes, preferred);
    reserve_insert_fluid_in(nodes, &pipes, fid, amount)
}

/// Fluid that no pipe or source could take (kept in memory only). Retried by
/// settle_pending once a pipe of the same network ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingFluid {
    /// Member pipes of the network that owns the fluid, as of when it was held.
    /// The entry matches a ticking network that contains any member still
    /// present. Kept even when every member is gone, so a pipe placed back at a
    /// member position can claim it.
    pub members: Vec<PosKey>,
    /// Fluid id.
    pub fluid: String,
    /// Millibuckets held.
    pub mb: i64,
}

fn is_fluid_pipe(nodes: &HashMap<PosKey, PipeNode>, k: &PosKey) -> bool {
    nodes.get(k).is_some_and(|n| n.kind == PipeKind::Fluid)
}

/// Retry holding buffers that belong to the network of current: an entry
/// matches when any of its member pipes is in that network. Members that no
/// longer exist are pruned, but if none remain the recorded members are kept so
/// the entry can still match later. What cannot be homed stays in pending.
pub fn settle_pending(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pending: &mut Vec<PendingFluid>,
    current: &PosKey,
) {
    if pending.is_empty() {
        return;
    }
    let net = connected_fluid_pipes(nodes, current);
    if net.is_empty() {
        return;
    }
    for p in pending.iter_mut() {
        let alive: Vec<PosKey> = p
            .members
            .iter()
            .filter(|m| is_fluid_pipe(nodes, m))
            .cloned()
            .collect();
        if !alive.is_empty() {
            p.members = alive;
        }
        if p.members.iter().any(|m| net.contains(m)) {
            let target = p
                .members
                .iter()
                .find(|m| net.contains(m) && is_fluid_pipe(nodes, m))
                .cloned()
                .unwrap_or_else(|| current.clone());
            p.mb = home_extracted_fluid(nodes, &target, &p.fluid, p.mb);
        }
    }
    pending.retain(|p| p.mb > 0);
}

/// Tank extract filter. `None` = skip (leader gone). `Some(filter)` is the IPC
/// fluid filter (`None` = any). Empty tanks on a live leader use `Some(None)`.
#[must_use]
pub fn tank_extract_filter(
    nodes: &HashMap<PosKey, PipeNode>,
    leader: &PosKey,
) -> Option<Option<String>> {
    if !nodes.contains_key(leader) {
        return None;
    }
    Some(network_fluid_id(nodes, leader))
}

/// Push `mb` of `fid` onto `pending`, tagged with `members` (or `origin` if empty).
pub fn hold_pending(
    pending: &mut Vec<PendingFluid>,
    members: &[PosKey],
    origin: &PosKey,
    fid: &str,
    mb: i64,
) {
    if mb <= 0 {
        return;
    }
    let members = if members.is_empty() {
        vec![origin.clone()]
    } else {
        members.to_vec()
    };
    pending.push(PendingFluid {
        members,
        fluid: fid.to_string(),
        mb,
    });
}

/// Home `got` mB after an extract IPC, then apply how much the source took
/// back (`reverse_accepted`). Remainder is held on `pending` (same policy as
/// the plugin: in-memory, retried by [`settle_pending`] next tick).
#[must_use]
pub fn account_extract_in(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pending: &mut Vec<PendingFluid>,
    origin: &PosKey,
    pipes: &[PosKey],
    fid: &str,
    got: i64,
    reverse_accepted: i64,
) -> i64 {
    if got <= 0 {
        return 0;
    }
    let leftover = home_extracted_fluid_in(nodes, pipes, fid, got);
    let rest = leftover.saturating_sub(reverse_accepted.max(0));
    hold_pending(pending, pipes, origin, fid, rest);
    rest
}

/// [`account_extract_in`] after a BFS from `leader`.
#[must_use]
pub fn account_extract(
    nodes: &mut HashMap<PosKey, PipeNode>,
    pending: &mut Vec<PendingFluid>,
    leader: &PosKey,
    fid: &str,
    got: i64,
    reverse_accepted: i64,
) -> i64 {
    let pipes = connected_fluid_pipes(nodes, leader);
    account_extract_in(nodes, pending, leader, &pipes, fid, got, reverse_accepted)
}

/// Rehome fluid tanks after a rebuild: carry into the new leader, split
/// proportionally when a network splits. Amounts that do not fit under the
/// 4000 mB cap go to `pending`.
pub fn settle_tanks(
    nodes: &mut HashMap<PosKey, PipeNode>,
    old: &[Network],
    new: &[Network],
    pending: &mut Vec<PendingFluid>,
) {
    let tanks: HashMap<PosKey, (Option<String>, i64)> = nodes
        .iter()
        .filter(|(_, n)| n.kind == PipeKind::Fluid)
        .map(|(k, n)| (k.clone(), (n.fluid_id.clone(), n.fluid_mb)))
        .collect();
    for n in nodes.values_mut() {
        if n.kind == PipeKind::Fluid {
            n.fluid_id = None;
            n.fluid_mb = 0;
        }
    }
    let new_index = index_of(new);
    let mut assigned: HashSet<usize> = HashSet::new();
    for old_net in old.iter().filter(|n| n.kind == PipeKind::Fluid) {
        let mut id: Option<String> = None;
        let mut total = 0i64;
        for p in &old_net.pipes {
            if let Some((fid, mb)) = tanks.get(p)
                && *mb > 0
            {
                if id.is_none() {
                    id = fid.clone();
                }
                if fid == &id {
                    total += mb;
                }
            }
        }
        let mut parts: HashMap<usize, usize> = HashMap::new();
        for p in &old_net.pipes {
            if let Some(&i) = new_index.get(p) {
                *parts.entry(i).or_insert(0) += 1;
            }
        }
        if parts.is_empty() || total <= 0 {
            continue;
        }
        let pipes_total: usize = parts.values().sum();
        let mut ids: Vec<usize> = parts.keys().copied().collect();
        ids.sort_unstable();
        let mut leftover = total;
        for (k, i) in ids.iter().copied().enumerate() {
            assigned.insert(i);
            let count = parts[&i];
            let share = if k + 1 == ids.len() {
                leftover
            } else {
                total * count as i64 / pipes_total as i64
            };
            leftover -= share;
            put_leader_tank(nodes, new, i, id.clone(), share, pending);
        }
    }
    for (i, net) in new.iter().enumerate() {
        if net.kind != PipeKind::Fluid || assigned.contains(&i) {
            continue;
        }
        let mut id = None;
        let mut mb = 0i64;
        for p in &net.pipes {
            if let Some((fid, amt)) = tanks.get(p)
                && *amt > 0
            {
                id = fid.clone();
                mb += amt;
            }
        }
        put_leader_tank(nodes, new, i, id, mb, pending);
    }
}

fn put_leader_tank(
    nodes: &mut HashMap<PosKey, PipeNode>,
    nets: &[Network],
    i: usize,
    id: Option<String>,
    mb: i64,
    pending: &mut Vec<PendingFluid>,
) {
    let mb = mb.max(0);
    if mb == 0 {
        return;
    }
    let Some(net) = nets.get(i) else {
        return;
    };
    let Some(fid) = id.as_deref() else {
        return;
    };
    let Some(origin) = net.pipes.first() else {
        return;
    };
    let walk = net.fluid_walk();
    let left = spread_fluid(nodes, walk, fid, mb);
    if left > 0 {
        hold_pending(pending, walk, origin, fid, left);
    }
}

/// Map of pipe pos → network index.
#[must_use]
pub fn index_of(networks: &[Network]) -> HashMap<PosKey, usize> {
    let mut m = HashMap::new();
    for (i, n) in networks.iter().enumerate() {
        for p in &n.pipes {
            m.insert(p.clone(), i);
        }
    }
    m
}

/// Side name for messages.
#[must_use]
pub fn side_name(side: usize) -> &'static str {
    SIDES[side % 6]
}

/// Upgrade items in **registration order** (after the three block items).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeItem {
    /// Path.
    pub path: &'static str,
    /// Id.
    pub id: &'static str,
    /// Display.
    pub display: &'static str,
    /// RGB.
    pub color: [u8; 3],
}

/// Wrench + filters + upgrades. Do not reorder.
pub const ITEMS: [UpgradeItem; 6] = [
    UpgradeItem {
        path: "wrench",
        id: "pipez:wrench",
        display: "Pipe Wrench",
        color: [0x90, 0x90, 0x98],
    },
    UpgradeItem {
        path: "item_filter",
        id: "pipez:item_filter",
        display: "Item Filter",
        color: [0xC8, 0xA0, 0x48],
    },
    UpgradeItem {
        path: "fluid_filter",
        id: "pipez:fluid_filter",
        display: "Fluid Filter",
        color: [0x3A, 0x7A, 0xC8],
    },
    UpgradeItem {
        path: "speed_upgrade",
        id: "pipez:speed_upgrade",
        display: "Speed Upgrade",
        color: [0xE8, 0xC4, 0x3A],
    },
    UpgradeItem {
        path: "stack_upgrade",
        id: "pipez:stack_upgrade",
        display: "Stack Upgrade",
        color: [0x4A, 0xE0, 0xE8],
    },
    UpgradeItem {
        path: "energy_upgrade",
        id: "pipez:energy_upgrade",
        display: "Energy Upgrade",
        color: [0xE0, 0x40, 0x38],
    },
];

/// Look up a pipe item.
#[must_use]
pub fn item_by_id(id: &str) -> Option<UpgradeItem> {
    ITEMS.iter().copied().find(|i| {
        i.id == id || i.path == id || i.id.strip_prefix("pipez:").is_some_and(|p| p == id)
    })
}

/// Apply an upgrade item to a node. Returns true if something changed.
pub fn apply_upgrade(node: &mut PipeNode, id: &str) -> bool {
    match item_by_id(id).map(|i| i.path) {
        Some("speed_upgrade") if node.speed < 3 => {
            node.speed += 1;
            true
        }
        Some("stack_upgrade") if node.kind == PipeKind::Item && node.stack == 0 => {
            node.stack = 1;
            true
        }
        Some("energy_upgrade") if node.kind == PipeKind::Energy && node.energy == 0 => {
            node.energy = 1;
            true
        }
        _ => false,
    }
}

/// Shaped recipe tuple.
pub type Shaped = (
    &'static str,
    &'static str,
    u8,
    &'static [&'static str],
    &'static [(char, &'static str)],
);

/// Survival recipes.
pub const RECIPES: &[Shaped] = &[
    (
        "pipez:item_pipe",
        "pipez:item_pipe",
        8,
        &["III", " R ", "III"],
        &[('I', "minecraft:iron_ingot"), ('R', "minecraft:redstone")],
    ),
    (
        "pipez:fluid_pipe",
        "pipez:fluid_pipe",
        8,
        &["III", " B ", "III"],
        &[('I', "minecraft:iron_ingot"), ('B', "minecraft:bucket")],
    ),
    (
        "pipez:energy_pipe",
        "pipez:energy_pipe",
        8,
        &["III", " R ", "III"],
        &[
            ('I', "minecraft:iron_ingot"),
            ('R', "minecraft:redstone_block"),
        ],
    ),
    (
        "pipez:wrench",
        "pipez:wrench",
        1,
        &["I I", " I ", " S "],
        &[('I', "minecraft:iron_ingot"), ('S', "minecraft:stick")],
    ),
    (
        "pipez:item_filter",
        "pipez:item_filter",
        1,
        &["P", "H"],
        &[('P', "minecraft:paper"), ('H', "minecraft:hopper")],
    ),
    (
        "pipez:fluid_filter",
        "pipez:fluid_filter",
        1,
        &["P", "B"],
        &[('P', "minecraft:paper"), ('B', "minecraft:bucket")],
    ),
    (
        "pipez:speed_upgrade",
        "pipez:speed_upgrade",
        1,
        &[" R ", "RGR", " R "],
        &[('R', "minecraft:redstone"), ('G', "minecraft:gold_ingot")],
    ),
    (
        "pipez:stack_upgrade",
        "pipez:stack_upgrade",
        1,
        &[" R ", "RDR", " R "],
        &[('R', "minecraft:redstone"), ('D', "minecraft:diamond")],
    ),
    (
        "pipez:energy_upgrade",
        "pipez:energy_upgrade",
        1,
        &[" R ", "RGR", " R "],
        &[('R', "minecraft:redstone"), ('G', "minecraft:gold_block")],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_order_is_stable() {
        assert_eq!(PipeKind::ALL[0].path(), "item_pipe");
        assert_eq!(PipeKind::ALL[2].path(), "energy_pipe");
        assert_eq!(ITEMS[0].path, "wrench");
        assert_eq!(ITEMS[5].path, "energy_upgrade");
    }

    #[test]
    fn rebuild_caches_two_item_pipes() {
        let mut nodes = HashMap::new();
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        nodes.insert(a.clone(), PipeNode::new(PipeKind::Item));
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Item));
        let nets = rebuild(&nodes);
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].pipes.len(), 2);
        assert!(nets[0].is_leader(&a));
        assert!(!nets[0].is_leader(&b));
    }

    #[test]
    fn disabled_side_splits_network() {
        let mut nodes = HashMap::new();
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut na = PipeNode::new(PipeKind::Item);
        // east is index 5
        na.modes[5] = SideMode::Disabled;
        nodes.insert(a, na);
        nodes.insert(b, PipeNode::new(PipeKind::Item));
        let nets = rebuild(&nodes);
        assert_eq!(nets.len(), 2);
    }

    #[test]
    fn extract_endpoints_ignore_other_pipes() {
        let mut nodes = HashMap::new();
        let a = PosKey::new("w", 0, 0, 0);
        let mut n = PipeNode::new(PipeKind::Item);
        n.modes[5] = SideMode::Extract; // east, empty neighbour
        nodes.insert(a.clone(), n);
        let nets = rebuild(&nodes);
        assert_eq!(nets[0].extracts.len(), 1);
        assert_eq!(nets[0].extracts[0].neighbor, a.neighbour(5));
    }

    #[test]
    fn redstone_mode_default_is_off_when_powered() {
        let n = PipeNode::new(PipeKind::Item);
        assert_eq!(n.redstone, RedstoneMode::OffWhenPowered);
        assert!(RedstoneMode::Ignore.allows_extract(true));
        assert!(RedstoneMode::Ignore.allows_extract(false));
        assert!(!RedstoneMode::OffWhenPowered.allows_extract(true));
        assert!(RedstoneMode::OffWhenPowered.allows_extract(false));
        assert!(RedstoneMode::OnWhenPowered.allows_extract(true));
        assert!(!RedstoneMode::OnWhenPowered.allows_extract(false));
        assert_eq!(RedstoneMode::parse(""), RedstoneMode::OffWhenPowered);
        assert_eq!(
            RedstoneMode::parse("ignore").next(),
            RedstoneMode::OffWhenPowered
        );
        assert_eq!(
            RedstoneMode::OffWhenPowered.next(),
            RedstoneMode::OnWhenPowered
        );
        assert_eq!(RedstoneMode::OnWhenPowered.next(), RedstoneMode::Ignore);
    }

    #[test]
    fn rates_scale_with_upgrades() {
        let mut n = PipeNode::new(PipeKind::Item);
        assert_eq!(n.item_rate(), 1);
        n.speed = 1;
        assert_eq!(n.item_rate(), 2);
        n.stack = 1;
        assert_eq!(n.item_rate(), 128);
        let mut e = PipeNode::new(PipeKind::Energy);
        assert_eq!(e.energy_rate(), 40);
        e.energy = 1;
        assert_eq!(e.energy_rate(), 160);
    }

    #[test]
    fn recipes_are_well_formed() {
        for (id, _, _, rows, keys) in RECIPES {
            let w = rows[0].len();
            for row in *rows {
                assert_eq!(row.len(), w, "{id}");
                for c in row.chars() {
                    assert!(c == ' ' || keys.iter().any(|(k, _)| *k == c), "{id} {c}");
                }
            }
        }
    }

    #[test]
    fn apply_upgrade_caps() {
        let mut n = PipeNode::new(PipeKind::Item);
        assert!(apply_upgrade(&mut n, "pipez:speed_upgrade"));
        assert!(apply_upgrade(&mut n, "stack_upgrade"));
        assert!(!apply_upgrade(&mut n, "pipez:energy_upgrade"));
        assert_eq!(n.speed, 1);
        assert_eq!(n.stack, 1);
    }

    #[test]
    fn fluid_tank_room() {
        let mut n = PipeNode::new(PipeKind::Fluid);
        assert_eq!(n.fluid_room(), crate::fluid::PIPE_TANK_MB);
        n.fluid_mb = 1000;
        assert_eq!(n.fluid_room(), crate::fluid::PIPE_TANK_MB - 1000);
    }

    #[test]
    fn settle_moves_tank_to_new_leader() {
        let a = PosKey::new("w", 1, 0, 0);
        let b = PosKey::new("w", 0, 0, 0);
        let mut nodes = HashMap::new();
        let mut na = PipeNode::new(PipeKind::Fluid);
        na.fluid_id = Some(crate::fluid::WATER.into());
        na.fluid_mb = 1000;
        nodes.insert(a.clone(), na);
        let old = rebuild(&nodes);
        assert!(old[0].is_leader(&a));
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Fluid));
        let new = rebuild(&nodes);
        assert!(new[0].is_leader(&b));
        settle_tanks(&mut nodes, &old, &new, &mut Vec::new());
        assert_eq!(nodes[&b].fluid_mb, 1000);
        assert_eq!(nodes[&a].fluid_mb, 0);
    }

    #[test]
    fn settle_splits_tank_when_network_splits() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        let mut na = PipeNode::new(PipeKind::Fluid);
        na.fluid_id = Some(crate::fluid::WATER.into());
        na.fluid_mb = 1000;
        nodes.insert(a.clone(), na);
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Fluid));
        let old = rebuild(&nodes);
        assert_eq!(old.len(), 1);
        nodes.get_mut(&a).unwrap().modes[5] = SideMode::Disabled;
        let new = rebuild(&nodes);
        assert_eq!(new.len(), 2);
        settle_tanks(&mut nodes, &old, &new, &mut Vec::new());
        let total = nodes[&a].fluid_mb + nodes[&b].fluid_mb;
        assert_eq!(total, 1000);
        assert!(nodes[&a].fluid_mb > 0 && nodes[&b].fluid_mb > 0);
    }

    #[test]
    fn salvage_moves_tank_off_broken_leader() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        let mut na = PipeNode::new(PipeKind::Fluid);
        na.fluid_id = Some(crate::fluid::WATER.into());
        na.fluid_mb = 900;
        nodes.insert(a.clone(), na);
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Fluid));
        let taken = nodes.remove(&a).unwrap();
        salvage_fluid(&mut nodes, &a, &taken, &mut Vec::new());
        assert_eq!(nodes[&b].fluid_mb, 900);
    }

    #[test]
    fn salvage_holds_when_only_neighbour_is_at_cap() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        let mut na = PipeNode::new(PipeKind::Fluid);
        na.fluid_id = Some(crate::fluid::WATER.into());
        na.fluid_mb = 1500;
        let mut nb = PipeNode::new(PipeKind::Fluid);
        nb.fluid_id = Some(crate::fluid::WATER.into());
        nb.fluid_mb = crate::fluid::PIPE_TANK_MB;
        nodes.insert(a.clone(), na);
        nodes.insert(b.clone(), nb);
        let taken = nodes.remove(&a).unwrap();
        let mut pending = Vec::new();
        salvage_fluid(&mut nodes, &a, &taken, &mut pending);
        assert_eq!(nodes[&b].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].mb, 1500);
    }

    fn water_pipe(mb: i64) -> PipeNode {
        let mut n = PipeNode::new(PipeKind::Fluid);
        n.fluid_id = Some(crate::fluid::WATER.into());
        n.fluid_mb = mb;
        n
    }

    #[test]
    fn settle_sums_tanks_when_networks_join() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 2, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), water_pipe(1000));
        nodes.insert(b.clone(), water_pipe(1000));
        let old = rebuild(&nodes);
        assert_eq!(old.len(), 2);
        nodes.insert(PosKey::new("w", 1, 0, 0), PipeNode::new(PipeKind::Fluid));
        let new = rebuild(&nodes);
        assert_eq!(new.len(), 1);
        settle_tanks(&mut nodes, &old, &new, &mut Vec::new());
        let total: i64 = nodes.values().map(|n| n.fluid_mb).sum();
        assert_eq!(total, 2000, "joining 1000+1000 must not overwrite");
    }

    #[test]
    fn settle_keeps_overflow_when_join_exceeds_cap() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 2, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), water_pipe(crate::fluid::PIPE_TANK_MB));
        nodes.insert(b.clone(), water_pipe(crate::fluid::PIPE_TANK_MB));
        let old = rebuild(&nodes);
        nodes.insert(PosKey::new("w", 1, 0, 0), PipeNode::new(PipeKind::Fluid));
        let new = rebuild(&nodes);
        let mut pending = Vec::new();
        settle_tanks(&mut nodes, &old, &new, &mut pending);
        let total: i64 = nodes.values().map(|n| n.fluid_mb).sum();
        assert_eq!(total, crate::fluid::PIPE_TANK_MB * 2);
        assert!(
            nodes
                .values()
                .all(|n| n.fluid_mb <= crate::fluid::PIPE_TANK_MB),
            "spread must stay at or under cap"
        );
        assert!(pending.is_empty(), "8000 mB fits in three 4000 mB pipes");
    }

    #[test]
    fn settle_sends_cap_leftover_to_pending() {
        let a = PosKey::new("w", 0, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), water_pipe(crate::fluid::PIPE_TANK_MB + 1500));
        let old = rebuild(&nodes);
        let new = rebuild(&nodes);
        let mut pending = Vec::new();
        settle_tanks(&mut nodes, &old, &new, &mut pending);
        assert_eq!(nodes[&a].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].mb, 1500);
    }

    #[test]
    fn network_room_sums_connected_compatible_pipes() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), water_pipe(1000));
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Fluid));
        let walk = connected_fluid_pipes(&nodes, &a);
        assert_eq!(
            network_room_for(&nodes, &walk, crate::fluid::WATER),
            crate::fluid::PIPE_TANK_MB - 1000 + crate::fluid::PIPE_TANK_MB
        );
        assert_eq!(network_room_for(&nodes, &walk, crate::fluid::LAVA), 0);
        let far = PosKey::new("w", 50, 0, 0);
        nodes.insert(far.clone(), PipeNode::new(PipeKind::Fluid));
        let walk = connected_fluid_pipes(&nodes, &a);
        assert_eq!(
            network_room_for(&nodes, &walk, crate::fluid::WATER),
            crate::fluid::PIPE_TANK_MB - 1000 + crate::fluid::PIPE_TANK_MB,
            "unrelated pipe must not add room"
        );
    }

    #[test]
    fn rebuild_caches_fluid_walk_from_leader() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), PipeNode::new(PipeKind::Fluid));
        nodes.insert(b.clone(), PipeNode::new(PipeKind::Fluid));
        let nets = rebuild(&nodes);
        assert_eq!(nets.len(), 1);
        assert_eq!(
            nets[0].walk,
            connected_fluid_pipes(&nodes, &nets[0].pipes[0])
        );
        assert!(!nets[0].walk.is_empty());
        let item = PosKey::new("w", 5, 0, 0);
        nodes.insert(item, PipeNode::new(PipeKind::Item));
        let nets = rebuild(&nodes);
        let item_net = nets.iter().find(|n| n.kind == PipeKind::Item).unwrap();
        assert!(item_net.walk.is_empty());
    }

    fn pipe_mb(nodes: &HashMap<PosKey, PipeNode>) -> i64 {
        nodes.values().map(|n| n.fluid_mb).sum()
    }

    #[test]
    fn home_extracted_when_leader_vanishes_goes_to_neighbour() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(other.clone(), water_pipe(900));
        let leftover = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 500);
        assert_eq!(leftover, 0);
        assert_eq!(nodes[&other].fluid_mb, 1400);
        assert_eq!(pipe_mb(&nodes), 1400);
    }

    #[test]
    fn home_extracted_onto_present_leader() {
        let leader = PosKey::new("w", 0, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), PipeNode::new(PipeKind::Fluid));
        let leftover = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 250);
        assert_eq!(leftover, 0);
        assert_eq!(nodes[&leader].fluid_mb, 250);
        assert_eq!(
            nodes[&leader].fluid_id.as_deref(),
            Some(crate::fluid::WATER)
        );
    }

    #[test]
    fn home_extracted_leftover_when_no_pipes_remain() {
        let leader = PosKey::new("w", 0, 0, 0);
        let leftover = home_extracted_fluid(&mut HashMap::new(), &leader, crate::fluid::WATER, 500);
        assert_eq!(leftover, 500);
    }

    #[test]
    fn home_extracted_leftover_when_remaining_pipe_has_other_fluid() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        let mut lava = PipeNode::new(PipeKind::Fluid);
        lava.fluid_id = Some(crate::fluid::LAVA.into());
        lava.fluid_mb = 100;
        nodes.insert(other, lava);
        let leftover = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 500);
        assert_eq!(leftover, 500);
    }

    #[test]
    fn reserve_then_leader_vanishes_successful_insert_does_not_dup() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), water_pipe(1000));
        nodes.insert(other.clone(), PipeNode::new(PipeKind::Fluid));
        let reserved = reserve_insert_fluid(&mut nodes, &leader, crate::fluid::WATER, 400);
        assert_eq!(reserved, 400);
        assert_eq!(nodes[&leader].fluid_mb, 600);
        let taken = nodes.remove(&leader).unwrap();
        salvage_fluid(&mut nodes, &leader, &taken, &mut Vec::new());
        assert_eq!(nodes[&other].fluid_mb, 600);
        assert_eq!(pipe_mb(&nodes), 600);
    }

    #[test]
    fn reserve_then_leader_vanishes_failed_insert_refunds() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), water_pipe(1000));
        nodes.insert(other.clone(), PipeNode::new(PipeKind::Fluid));
        let reserved = reserve_insert_fluid(&mut nodes, &leader, crate::fluid::WATER, 400);
        let taken = nodes.remove(&leader).unwrap();
        salvage_fluid(&mut nodes, &leader, &taken, &mut Vec::new());
        let leftover = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, reserved);
        assert_eq!(leftover, 0);
        assert_eq!(nodes[&other].fluid_mb, 1000);
        assert_eq!(pipe_mb(&nodes), 1000);
    }

    #[test]
    fn reserve_after_leader_vanished_takes_from_salvage_target() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), water_pipe(1000));
        nodes.insert(other.clone(), PipeNode::new(PipeKind::Fluid));
        let taken = nodes.remove(&leader).unwrap();
        salvage_fluid(&mut nodes, &leader, &taken, &mut Vec::new());
        let reserved = reserve_insert_fluid(&mut nodes, &leader, crate::fluid::WATER, 400);
        assert_eq!(reserved, 400);
        assert_eq!(nodes[&other].fluid_mb, 600);
        assert_eq!(
            network_fluid_id(&nodes, &leader).as_deref(),
            Some(crate::fluid::WATER)
        );
    }

    fn fluid_line(xs: &[i32]) -> HashMap<PosKey, PipeNode> {
        xs.iter()
            .map(|x| (PosKey::new("w", *x, 0, 0), PipeNode::new(PipeKind::Fluid)))
            .collect()
    }

    #[test]
    fn reserve_never_takes_from_another_network() {
        let a = PosKey::new("w", 0, 0, 0);
        let b = PosKey::new("w", 50, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(a.clone(), water_pipe(100));
        nodes.insert(b.clone(), water_pipe(2000));
        let got = reserve_insert_fluid(&mut nodes, &a, crate::fluid::WATER, 333);
        assert_eq!(got, 100, "only this network's fluid can be reserved");
        assert_eq!(nodes[&b].fluid_mb, 2000);
        assert_eq!(network_fluid_id(&nodes, &a), None);
        assert_eq!(
            network_fluid_id(&nodes, &b).as_deref(),
            Some(crate::fluid::WATER)
        );
    }

    #[test]
    fn home_with_leader_gone_stays_in_its_network() {
        let leader = PosKey::new("w", 0, 0, 0);
        let near = PosKey::new("w", 1, 0, 0);
        let far = PosKey::new("w", 50, 0, 0);
        let mut nodes = fluid_line(&[1, 2]);
        nodes.insert(far.clone(), water_pipe(2000));
        let left = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 500);
        assert_eq!(left, 0);
        assert_eq!(nodes[&near].fluid_mb, 500);
        assert_eq!(nodes[&far].fluid_mb, 2000);
    }

    #[test]
    fn home_with_no_network_left_returns_everything() {
        let leader = PosKey::new("w", 0, 0, 0);
        let far = PosKey::new("w", 50, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(far.clone(), water_pipe(10));
        let left = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 500);
        assert_eq!(left, 500, "unrelated network must not absorb it");
        assert_eq!(nodes[&far].fluid_mb, 10);
    }

    #[test]
    fn home_never_mixes_fluids_inside_a_network() {
        let leader = PosKey::new("w", 0, 0, 0);
        let mut nodes = fluid_line(&[0, 1]);
        for n in nodes.values_mut() {
            n.fluid_id = Some(crate::fluid::LAVA.into());
            n.fluid_mb = 100;
        }
        let left = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 300);
        assert_eq!(left, 300);
        assert_eq!(pipe_mb(&nodes), 200);
    }

    #[test]
    fn disabled_side_is_not_a_connected_network() {
        let leader = PosKey::new("w", 0, 0, 0);
        let mut nodes = fluid_line(&[1]);
        // pipe at x=1 has its west side (towards the vanished leader) disabled
        nodes.get_mut(&PosKey::new("w", 1, 0, 0)).unwrap().modes[4] = SideMode::Disabled;
        let left = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 300);
        assert_eq!(left, 300);
    }

    #[test]
    fn refund_with_no_room_is_held_then_retried() {
        let leader = PosKey::new("w", 0, 0, 0);
        let other = PosKey::new("w", 1, 0, 0);
        let mut nodes = HashMap::new();
        let mut lava = PipeNode::new(PipeKind::Fluid);
        lava.fluid_id = Some(crate::fluid::LAVA.into());
        lava.fluid_mb = 50;
        nodes.insert(other.clone(), lava);
        let rest = home_extracted_fluid(&mut nodes, &leader, crate::fluid::WATER, 400);
        assert_eq!(rest, 400);
        // members recorded as hold_fluid does for a vanished leader
        let mut pending = vec![PendingFluid {
            members: connected_fluid_pipes(&nodes, &leader),
            fluid: crate::fluid::WATER.into(),
            mb: rest,
        }];
        settle_pending(&mut nodes, &mut pending, &other);
        assert_eq!(pending[0].mb, 400, "still no compatible pipe");
        // lava drains, the pipe is empty, the held water fits again
        nodes.get_mut(&other).unwrap().fluid_mb = 0;
        nodes.get_mut(&other).unwrap().fluid_id = None;
        settle_pending(&mut nodes, &mut pending, &other);
        assert!(pending.is_empty());
        assert_eq!(nodes[&other].fluid_mb, 400);
    }

    #[test]
    fn pending_is_not_released_into_unrelated_network() {
        let anchor = PosKey::new("w", 0, 0, 0);
        let far = PosKey::new("w", 50, 0, 0);
        let mut nodes = HashMap::new();
        nodes.insert(far.clone(), PipeNode::new(PipeKind::Fluid));
        let mut pending = vec![PendingFluid {
            members: vec![anchor.clone()],
            fluid: crate::fluid::WATER.into(),
            mb: 300,
        }];
        settle_pending(&mut nodes, &mut pending, &far);
        assert_eq!(pending[0].mb, 300);
        assert_eq!(nodes[&far].fluid_mb, 0);
    }

    fn xs(x: i32) -> PosKey {
        PosKey::new("w", x, 0, 0)
    }

    #[test]
    fn pending_matches_distant_member_after_anchor_and_neighbours_gone() {
        let mut nodes = HashMap::new();
        for x in 0..5 {
            nodes.insert(xs(x), PipeNode::new(PipeKind::Fluid));
        }
        let members = connected_fluid_pipes(&nodes, &xs(0));
        assert_eq!(members.len(), 5);
        let mut pending = vec![PendingFluid {
            members,
            fluid: crate::fluid::WATER.into(),
            mb: 300,
        }];
        // anchor 0 and its only neighbour 1 are broken; 2..4 remain
        for x in 0..2 {
            nodes.remove(&xs(x));
        }
        settle_pending(&mut nodes, &mut pending, &xs(4));
        assert!(pending.is_empty(), "distant member must still match");
        assert_eq!(pipe_mb(&nodes), 300);
        assert_eq!(nodes[&xs(2)].fluid_mb, 300);
    }

    #[test]
    fn pending_kept_when_all_members_gone_and_not_given_to_new_network() {
        let mut nodes = HashMap::new();
        for x in 0..3 {
            nodes.insert(xs(x), PipeNode::new(PipeKind::Fluid));
        }
        let members = connected_fluid_pipes(&nodes, &xs(0));
        let mut pending = vec![PendingFluid {
            members: members.clone(),
            fluid: crate::fluid::WATER.into(),
            mb: 300,
        }];
        for x in 0..3 {
            nodes.remove(&xs(x));
        }
        // a different network built next to the old anchor
        nodes.insert(PosKey::new("w", 0, 0, 1), PipeNode::new(PipeKind::Fluid));
        settle_pending(&mut nodes, &mut pending, &PosKey::new("w", 0, 0, 1));
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].members, members, "members kept while none exist");
        assert_eq!(pipe_mb(&nodes), 0);
        // a pipe placed back at a member position claims it
        nodes.insert(xs(2), PipeNode::new(PipeKind::Fluid));
        settle_pending(&mut nodes, &mut pending, &xs(2));
        assert!(pending.is_empty());
        assert_eq!(nodes[&xs(2)].fluid_mb, 300);
    }

    #[test]
    fn salvage_respects_disabled_sides() {
        let mut nodes = HashMap::new();
        let mut a = water_pipe(900);
        a.modes[5] = SideMode::Disabled; // east side of a towards b
        nodes.insert(xs(0), a);
        nodes.insert(xs(1), PipeNode::new(PipeKind::Fluid));
        let taken = nodes.remove(&xs(0)).unwrap();
        let mut pending = Vec::new();
        salvage_fluid(&mut nodes, &xs(0), &taken, &mut pending);
        assert_eq!(nodes[&xs(1)].fluid_mb, 0);
        assert!(pending.is_empty(), "no connected pipe: last pipe, dropped");

        let mut nodes = HashMap::new();
        nodes.insert(xs(0), water_pipe(900));
        let mut b = PipeNode::new(PipeKind::Fluid);
        b.modes[4] = SideMode::Disabled; // west side of b facing a
        nodes.insert(xs(1), b);
        let taken = nodes.remove(&xs(0)).unwrap();
        salvage_fluid(&mut nodes, &xs(0), &taken, &mut pending);
        assert_eq!(nodes[&xs(1)].fluid_mb, 0);
    }

    #[test]
    fn salvage_skips_incompatible_neighbour_and_spreads_further() {
        // a(leader) - b(lava) - c(empty): b cannot take water, c can
        let mut nodes = HashMap::new();
        nodes.insert(xs(0), water_pipe(900));
        let mut lava = PipeNode::new(PipeKind::Fluid);
        lava.fluid_id = Some(crate::fluid::LAVA.into());
        lava.fluid_mb = 100;
        nodes.insert(xs(1), lava);
        nodes.insert(xs(2), PipeNode::new(PipeKind::Fluid));
        let taken = nodes.remove(&xs(0)).unwrap();
        let mut pending = Vec::new();
        salvage_fluid(&mut nodes, &xs(0), &taken, &mut pending);
        assert_eq!(nodes[&xs(2)].fluid_mb, 900);
        assert!(pending.is_empty());
    }

    #[test]
    fn salvage_holds_fluid_when_connected_pipes_cannot_take_it() {
        let mut nodes = HashMap::new();
        nodes.insert(xs(0), water_pipe(900));
        let mut lava = PipeNode::new(PipeKind::Fluid);
        lava.fluid_id = Some(crate::fluid::LAVA.into());
        lava.fluid_mb = 100;
        nodes.insert(xs(1), lava);
        let taken = nodes.remove(&xs(0)).unwrap();
        let mut pending = Vec::new();
        salvage_fluid(&mut nodes, &xs(0), &taken, &mut pending);
        assert_eq!(nodes[&xs(1)].fluid_mb, 100);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].mb, 900);
    }

    #[test]
    fn salvage_spreads_without_exceeding_cap() {
        let mut nodes = HashMap::new();
        nodes.insert(xs(0), water_pipe(3000));
        nodes.insert(xs(1), water_pipe(crate::fluid::PIPE_TANK_MB));
        nodes.insert(xs(2), PipeNode::new(PipeKind::Fluid));
        let taken = nodes.remove(&xs(0)).unwrap();
        salvage_fluid(&mut nodes, &xs(0), &taken, &mut Vec::new());
        assert_eq!(nodes[&xs(1)].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(nodes[&xs(2)].fluid_mb, 3000);
    }

    #[test]
    fn home_spreads_then_leftover_when_at_cap() {
        let mut nodes = HashMap::new();
        nodes.insert(xs(0), water_pipe(crate::fluid::PIPE_TANK_MB - 500));
        nodes.insert(xs(1), PipeNode::new(PipeKind::Fluid));
        let left = home_extracted_fluid(&mut nodes, &xs(0), crate::fluid::WATER, 1500);
        assert_eq!(left, 0);
        assert_eq!(nodes[&xs(0)].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(nodes[&xs(1)].fluid_mb, 1000);
        let left = home_extracted_fluid(&mut nodes, &xs(0), crate::fluid::WATER, 3000 + 700);
        assert_eq!(left, 700, "never exceed 4000 mB per pipe");
        assert_eq!(nodes[&xs(1)].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(nodes[&xs(0)].fluid_mb, crate::fluid::PIPE_TANK_MB);
    }

    #[test]
    fn tank_extract_filter_skips_when_leader_gone() {
        let leader = xs(0);
        let other = xs(1);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), PipeNode::new(PipeKind::Fluid));
        nodes.insert(other.clone(), PipeNode::new(PipeKind::Fluid));
        assert_eq!(tank_extract_filter(&nodes, &leader), Some(None));
        let taken = nodes.remove(&leader).unwrap();
        salvage_fluid(&mut nodes, &leader, &taken, &mut Vec::new());
        assert_eq!(
            tank_extract_filter(&nodes, &leader),
            None,
            "gone leader must skip, not extract with a None filter"
        );
    }

    #[test]
    fn tick_extract_across_simulated_await() {
        // Simulate: budget on live leader, IPC await (leader breaks), then either
        // skip the commit or home an already-committed pull.
        let leader = xs(0);
        let other = xs(1);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), PipeNode::new(PipeKind::Fluid));
        nodes.insert(other.clone(), PipeNode::new(PipeKind::Fluid));
        let room = nodes[&leader].fluid_room();
        assert_eq!(room, crate::fluid::PIPE_TANK_MB);
        assert!(tank_extract_filter(&nodes, &leader).is_some());

        let taken = nodes.remove(&leader).unwrap();
        salvage_fluid(&mut nodes, &leader, &taken, &mut Vec::new());
        assert!(
            tank_extract_filter(&nodes, &leader).is_none(),
            "after await: skip commit extract"
        );

        // In-flight extract already committed 500 mB from the tank.
        let mut pending = Vec::new();
        let rest = account_extract(
            &mut nodes,
            &mut pending,
            &leader,
            crate::fluid::WATER,
            500,
            0,
        );
        assert_eq!(rest, 0);
        assert_eq!(nodes[&other].fluid_mb, 500);
        assert!(pending.is_empty());
    }

    #[test]
    fn partial_reverse_into_full_tank_holds_remainder() {
        let leader = xs(0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), water_pipe(crate::fluid::PIPE_TANK_MB));
        let mut pending = Vec::new();
        // 500 extracted, network full, source tank accepted 200
        let rest = account_extract(
            &mut nodes,
            &mut pending,
            &leader,
            crate::fluid::WATER,
            500,
            200,
        );
        assert_eq!(rest, 300);
        assert_eq!(nodes[&leader].fluid_mb, crate::fluid::PIPE_TANK_MB);
        assert_eq!(pending[0].mb, 300);
        settle_pending(&mut nodes, &mut pending, &leader);
        assert_eq!(pending[0].mb, 300, "still no room; held for next tick");
    }

    #[test]
    fn partial_reverse_into_cauldron_holds_remainder() {
        let leftover = 1000;
        let (_, rest) = crate::fluid::reverse_into_cauldron(
            "minecraft:water_cauldron",
            2,
            crate::fluid::WATER,
            leftover,
        );
        assert_eq!(rest, leftover - crate::fluid::WATER_LEVEL_MB);
        let leader = xs(0);
        let mut nodes = HashMap::new();
        nodes.insert(leader.clone(), water_pipe(crate::fluid::PIPE_TANK_MB));
        let mut pending = Vec::new();
        let held = account_extract(
            &mut nodes,
            &mut pending,
            &leader,
            crate::fluid::WATER,
            leftover,
            leftover - rest,
        );
        assert_eq!(held, rest);
        assert_eq!(pending[0].mb, rest);
    }
}

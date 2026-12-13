//! Host wiring.

use std::cell::RefCell;
use std::collections::HashMap;

use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::data_components::DataComponent;
use pumpkin_plugin_api::events::{
    BlockBreakEvent, BlockPlaceEvent, EventHandler, EventRef, InventoryClickEvent,
    InventoryCloseEvent, PlayerInteractEvent, PlayerJoinEvent, PluginBlockEntityTickEvent,
    PluginBlockNeighborUpdateEvent,
};
use pumpkin_plugin_api::gui::Gui;
use pumpkin_plugin_api::host::block_content::{
    self, BlockBox, BlockDefinition, BlockDrops, BlockProperty, BlockShape, ConnectDirection,
    ConnectRule, ConnectTarget, PropertyKind, PropertyValue, ShapePart,
};
use pumpkin_plugin_api::host::command::{
    Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
};
use pumpkin_plugin_api::host::event::EventPriority;
use pumpkin_plugin_api::host::item_content::{self, ItemDefinition};
use pumpkin_plugin_api::host::world as world_host;
use pumpkin_plugin_api::inventory::Inventory;
use pumpkin_plugin_api::inventory_wit::ContainerFace;
use pumpkin_plugin_api::item_stack::TypedComponent;
use pumpkin_plugin_api::permissions;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::plugin_block_entity;
use pumpkin_plugin_api::resource_pack;
use pumpkin_plugin_api::world::{BlockDirection, BlockFlags, BlockPos, World};
use pumpkin_plugin_api::{
    Context, Ingredient, ItemStack, Plugin, PluginMetadata, Result, Screen, Server,
    ShapedRecipeBuilder, TextComponent, block_entity::BlockEntityType, events_wit::InteractAction,
};
use serde::{Deserialize, Serialize};
use tech_common::filter::{self, FilterMode};
use tech_common::fluid;
use tech_common::host;
use tech_common::ipc::{
    IRONCHESTS_PLUGIN, InvAt, InvExtract, InvInsert, InvPeek, decode_ok, encode_request,
};
use tech_common::pf;
use tech_common::pipe::{
    self, ITEMS, NBT_FIELD, Network, PendingFluid, PipeKind, PipeNode, RedstoneMode, SideMode,
    account_extract_in, apply_upgrade, hold_pending, home_extracted_fluid_in, index_of,
    network_fluid_id_in, network_room, network_room_for, rebuild, reserve_insert_fluid_in,
    salvage_fluid, settle_pending, settle_tanks, side_name,
};
use tech_common::pos::PosKey;
use tech_common::redstone;
use tech_common::stack::{self, Stack};
use tech_common::tanks;
use tech_common::{global_state, nbt};

use crate::pack;

const CORE_MIN: f64 = 6.0 / 16.0;
const CORE_MAX: f64 = 10.0 / 16.0;
const OPEN_DEDUPE: std::time::Duration = std::time::Duration::from_millis(400);

const CONNECT_SIDES: [(&str, ConnectDirection); 6] = [
    ("north", ConnectDirection::North),
    ("south", ConnectDirection::South),
    ("east", ConnectDirection::East),
    ("west", ConnectDirection::West),
    ("up", ConnectDirection::Up),
    ("down", ConnectDirection::Down),
];

#[derive(Clone, Copy)]
struct BlockIds {
    base: u32,
    count: u32,
}

struct Session {
    key: PosKey,
    inv: Inventory,
}

#[derive(Default)]
struct State {
    blocks: HashMap<&'static str, BlockIds>,
    pipes: HashMap<PosKey, PipeNode>,
    networks: Vec<Network>,
    index: HashMap<PosKey, usize>,
    dirty: bool,
    sessions: HashMap<(u64, u64, u8), Session>,
    recent_opens: HashMap<(u64, u64), (PosKey, std::time::Instant)>,
    pack_sha1: String,
    pack_url: String,
    since_save: HashMap<PosKey, u32>,
    powered: HashMap<PosKey, bool>,
    /// Fluid no pipe or source could take; retried every fluid tick (not saved).
    pending_fluid: Vec<PendingFluid>,
    last_saved: HashMap<PosKey, Saved>,
}

global_state! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Saved {
    kind: String,
    modes: Vec<String>,
    filters: Vec<Option<String>>,
    filter_mode: String,
    speed: u8,
    stack: u8,
    energy: u8,
    fluid_id: Option<String>,
    fluid_mb: i64,
    #[serde(default)]
    redstone: String,
}

struct PipesPlugin;

impl Plugin for PipesPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: pipe::NAMESPACE.into(),
            version: crate::VERSION.into(),
            authors: vec!["PumpkinSlop".into()],
            description: "Pipez-style item, fluid and energy pipes.".into(),
            dependencies: vec![IRONCHESTS_PLUGIN.into(), pf::PLUGIN_ID.into()],
            permissions: vec![
                permissions::FS_READ_DATA.into(),
                permissions::FS_WRITE_DATA.into(),
                "registry.blocks".into(),
                "registry.items".into(),
            ],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        register_content()?;
        let mut recipes = 0;
        for (id, out, count, rows, keys) in pipe::RECIPES {
            let mut b = ShapedRecipeBuilder::new(*id, ItemStack::new(out, *count))
                .pattern(rows.iter().copied());
            for (c, item) in *keys {
                b = b.key(*c, Ingredient::item(*item));
            }
            match b.register_to_context(&context).await {
                Ok(()) => recipes += 1,
                Err(e) => tracing::warn!(id, error = ?e, "pipez recipe failed"),
            }
        }
        build_pack().await?;
        context.register_event_handler::<BlockPlaceEvent, _>(OnPlace, EventPriority::Normal, true);
        context.register_event_handler::<PlayerInteractEvent, _>(
            OnInteract,
            EventPriority::High,
            true,
        );
        // Lowest runs last (fork: Highest first). Teams/protect cancel at High.
        context.register_event_handler::<BlockBreakEvent, _>(OnBreak, EventPriority::Lowest, true);
        context.register_event_handler::<InventoryClickEvent, _>(
            OnClick,
            EventPriority::High,
            true,
        );
        context.register_event_handler::<InventoryCloseEvent, _>(
            OnClose,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PluginBlockEntityTickEvent, _>(
            OnTick,
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<PlayerJoinEvent, _>(OnJoin, EventPriority::Normal, false);
        redstone::install_neighbor_hook(&context, OnNeighbor);
        let kit = Command::new(&["pipez".to_string()], "Pipez")
            .then(CommandNode::literal("kit").execute(KitCmd));
        if let Err(e) = context.register_permission(&pumpkin_plugin_api::permission::Permission {
            node: "pipez:pipez.command".to_owned(),
            description: "Use /pipez".to_owned(),
            default: pumpkin_plugin_api::permission::PermissionDefault::Op(
                pumpkin_plugin_api::permission::PermissionLevel::Two,
            ),
            children: Vec::new(),
        }) {
            tracing::warn!("pipez register permission failed: {e}");
        }
        context
            .register_command(kit, "pipez.command".to_owned())
            .await;
        tracing::info!(recipes, "pipez loaded");
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        Ok(())
    }
}

fn bx(a: [f64; 6]) -> BlockBox {
    BlockBox {
        min_x: a[0],
        min_y: a[1],
        min_z: a[2],
        max_x: a[3],
        max_y: a[4],
        max_z: a[5],
    }
}

fn cable_arm(side: &str) -> [f64; 6] {
    let (l, h) = (CORE_MIN, CORE_MAX);
    match side {
        "north" => [l, l, 0.0, h, h, l],
        "south" => [l, l, h, h, h, 1.0],
        "east" => [h, l, l, 1.0, h, h],
        "west" => [0.0, l, l, l, h, h],
        "up" => [l, h, l, h, 1.0, h],
        _ => [l, 0.0, l, h, l, h],
    }
}

fn definition(kind: PipeKind) -> BlockDefinition {
    let tag = format!("pipez:{}", kind.path());
    BlockDefinition {
        key: kind.block_id().into(),
        properties: CONNECT_SIDES
            .iter()
            .map(|(name, _)| BlockProperty {
                name: (*name).into(),
                kind: PropertyKind::Boolean,
            })
            .collect(),
        default_state: CONNECT_SIDES
            .iter()
            .map(|(name, _)| PropertyValue {
                name: (*name).into(),
                value: "false".into(),
            })
            .collect(),
        hardness: 0.35,
        blast_resistance: 0.35,
        requires_correct_tool: false,
        sound_type: "metal".into(),
        luminance: 0,
        can_occlude: false,
        replaceable: false,
        map_color: 0,
        collision_shape: BlockShape::Boxes(vec![bx([
            CORE_MIN, CORE_MIN, CORE_MIN, CORE_MAX, CORE_MAX, CORE_MAX,
        ])]),
        selection_shape: BlockShape::Boxes(vec![bx([
            CORE_MIN, CORE_MIN, CORE_MIN, CORE_MAX, CORE_MAX, CORE_MAX,
        ])]),
        shape_parts: CONNECT_SIDES
            .iter()
            .map(|(name, _)| ShapePart {
                when: vec![PropertyValue {
                    name: (*name).into(),
                    value: "true".into(),
                }],
                boxes: vec![bx(cable_arm(name))],
            })
            .collect(),
        connect_rules: CONNECT_SIDES
            .iter()
            .map(|(name, dir)| ConnectRule {
                property: (*name).into(),
                direction: *dir,
                target: ConnectTarget::Tag(tag.clone()),
            })
            .collect(),
        drops: BlockDrops::SelfItem,
        tags: vec!["minecraft:mineable/pickaxe".into(), tag],
    }
}

fn register_content() -> Result<()> {
    for k in PipeKind::ALL {
        block_content::register_block(&definition(k))
            .map_err(|e| format!("block {}: {e}", k.path()))?;
        plugin_block_entity::register_type(k.block_id(), true)
            .map_err(|e| format!("be {}: {e}", k.path()))?;
        item_content::register_item(&ItemDefinition {
            key: k.block_id().into(),
            components: vec![],
            max_stack_size: None,
        })
        .map_err(|e| format!("item {}: {e}", k.path()))?;
        block_content::set_block_item(k.block_id(), k.block_id())
            .map_err(|e| format!("block item {}: {e}", k.path()))?;
        let tag = format!("pipez:{}", k.path());
        block_content::register_block_tag(&tag, &[k.block_id().to_string()])
            .map_err(|e| format!("tag {}: {e}", k.path()))?;
    }
    for i in ITEMS {
        item_content::register_item(&ItemDefinition {
            key: i.id.into(),
            components: vec![],
            max_stack_size: None,
        })
        .map_err(|e| format!("item {}: {e}", i.path))?;
    }
    let entries = block_content::get_registered_blocks();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        for k in PipeKind::ALL {
            let entry = entries
                .iter()
                .find(|e| e.key == k.block_id())
                .ok_or_else(|| format!("{} missing after registration", k.path()))?;
            st.blocks.insert(
                k.path(),
                BlockIds {
                    base: entry.base_state_id,
                    count: entry.state_count,
                },
            );
        }
        Ok::<(), String>(())
    })?;
    Ok(())
}

async fn build_pack() -> Result<()> {
    let builder = resource_pack::create_builder();
    for a in pack::assets() {
        builder
            .add_asset(&a.path, &a.data)
            .map_err(|e| format!("pack {}: {e}", a.path))?;
    }
    let built = builder
        .build()
        .await
        .map_err(|e| format!("pack build: {e}"))?;
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.pack_sha1 = built.sha1;
        st.pack_url = built.url;
    });
    Ok(())
}

fn world_key(world: &World) -> String {
    world.get_uuid().to_string()
}

fn key_of(world: &World, pos: BlockPos) -> PosKey {
    PosKey::new(world_key(world), pos.x, pos.y, pos.z)
}

fn kind_at(world: &World, pos: BlockPos) -> Option<PipeKind> {
    let id = world.get_block_state_id(pos) as u32;
    STATE.with(|s| {
        let st = s.borrow();
        for k in PipeKind::ALL {
            if let Some(b) = st.blocks.get(k.path())
                && b.count > 0
                && id >= b.base
                && id < b.base + b.count
            {
                return Some(k);
            }
        }
        None
    })
}

fn mark_dirty() {
    STATE.with(|s| s.borrow_mut().dirty = true);
}

fn face_side(face: BlockDirection) -> usize {
    match face {
        BlockDirection::Down => 0,
        BlockDirection::Up => 1,
        BlockDirection::North => 2,
        BlockDirection::South => 3,
        BlockDirection::West => 4,
        BlockDirection::East => 5,
    }
}

fn container_face(side: usize) -> ContainerFace {
    match side % 6 {
        0 => ContainerFace::Down,
        1 => ContainerFace::Up,
        2 => ContainerFace::North,
        3 => ContainerFace::South,
        4 => ContainerFace::West,
        _ => ContainerFace::East,
    }
}

fn bp(pos: &PosKey) -> BlockPos {
    BlockPos {
        x: pos.x,
        y: pos.y,
        z: pos.z,
    }
}

fn refresh_power(world: &World, pos: BlockPos, key: &PosKey) {
    let powered = redstone::is_powered(world, pos);
    STATE.with(|s| {
        s.borrow_mut().powered.insert(key.clone(), powered);
    });
}

fn extract_enabled(world: &World, pipe: &PosKey) -> bool {
    let (mode, cached) = STATE.with(|s| {
        let st = s.borrow();
        let mode = st.pipes.get(pipe).map(|n| n.redstone).unwrap_or_default();
        (mode, st.powered.get(pipe).copied())
    });
    if mode == RedstoneMode::Ignore {
        return true;
    }
    let powered = cached.unwrap_or_else(|| {
        let p = redstone::is_powered(world, bp(pipe));
        STATE.with(|s| {
            s.borrow_mut().powered.insert(pipe.clone(), p);
        });
        p
    });
    mode.allows_extract(powered)
}

struct OnNeighbor;
impl EventHandler<PluginBlockNeighborUpdateEvent> for OnNeighbor {
    async fn handle(&self, _server: Server, event: EventRef<'_, PluginBlockNeighborUpdateEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = key_of(&ev.target_world, ev.position);
        let is_pipe = STATE.with(|s| s.borrow().pipes.contains_key(&key));
        if is_pipe {
            refresh_power(&ev.target_world, ev.position, &key);
        }
    }
}

struct OnPlace;
impl EventHandler<BlockPlaceEvent> for OnPlace {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(kind) = PipeKind::parse(&ev.block_placed) else {
            return;
        };
        if ev.cancelled {
            return;
        }
        let _ = ev
            .target_world
            .set_plugin_block_entity(ev.block_pos, kind.block_id());
        let key = key_of(&ev.target_world, ev.block_pos);
        STATE.with(|s| {
            s.borrow_mut().pipes.insert(key, PipeNode::new(kind));
        });
        mark_dirty();
    }
}

struct OnBreak;
impl EventHandler<BlockBreakEvent> for OnBreak {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        let Ok(ev) = event.get() else { return };
        if !host::break_committed(ev.cancelled) {
            return;
        }
        let key = key_of(&ev.target_world, ev.block_pos);
        if let Some(kind) =
            kind_at(&ev.target_world, ev.block_pos).or_else(|| PipeKind::parse(&ev.block))
        {
            restore(&ev.target_world, ev.block_pos, &key, kind);
        }
        let removed = STATE.with(|s| s.borrow_mut().pipes.remove(&key));
        if let Some(node) = removed {
            STATE.with(|s| {
                let mut st = s.borrow_mut();
                {
                    let State {
                        pipes,
                        pending_fluid,
                        ..
                    } = &mut *st;
                    salvage_fluid(pipes, &key, &node, pending_fluid);
                }
                st.powered.remove(&key);
                st.since_save.remove(&key);
                st.last_saved.remove(&key);
                st.dirty = true;
            });
            drop_upgrades(&ev.target_world, ev.block_pos, &node).await;
        }
    }
}

async fn drop_upgrades(world: &World, pos: BlockPos, node: &PipeNode) {
    let at = (
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 0.5,
        f64::from(pos.z) + 0.5,
    );
    if node.speed > 0 {
        let _ = world
            .drop_item_naturally(at, ItemStack::new("pipez:speed_upgrade", node.speed))
            .await;
    }
    if node.stack > 0 {
        let _ = world
            .drop_item_naturally(at, ItemStack::new("pipez:stack_upgrade", 1))
            .await;
    }
    if node.energy > 0 {
        let _ = world
            .drop_item_naturally(at, ItemStack::new("pipez:energy_upgrade", 1))
            .await;
    }
}

struct OnInteract;
impl EventHandler<PlayerInteractEvent> for OnInteract {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.action != InteractAction::RightClickBlock {
            return;
        }
        let Some(pos) = ev.clicked_pos else { return };
        let Some(kind) = kind_at(&ev.target_world, pos) else {
            return;
        };
        let key = key_of(&ev.target_world, pos);
        restore(&ev.target_world, pos, &key, kind);
        let held = match ev.player.get_inventory().get_main_hand() {
            Some(h) => stack::normalize(&h.get_registry_key().await),
            None => String::new(),
        };
        if held == "pipez:wrench" {
            let side = ev.clicked_face.map(face_side).unwrap_or(2);
            let mode = STATE.with(|s| {
                let mut st = s.borrow_mut();
                let node = st
                    .pipes
                    .entry(key.clone())
                    .or_insert_with(|| PipeNode::new(kind));
                node.modes[side] = node.modes[side].next();
                node.modes[side]
            });
            mark_dirty();
            ev.player.send_system_message(
                TextComponent::text(&format!("{}: {}", side_name(side), mode.as_str())),
                true,
            );
            let _ = event.update(|e| e.cancelled = true);
            return;
        }
        if apply_held_upgrade(&key, kind, &held) {
            consume_upgrade(&ev.player, &held).await;
            ev.player
                .send_system_message(TextComponent::text("Upgrade installed"), true);
            mark_dirty();
            let _ = event.update(|e| e.cancelled = true);
            return;
        }
        let open_filter =
            ev.player.is_sneaking() || held == "pipez:item_filter" || held == "pipez:fluid_filter";
        if open_filter {
            let _ = event.update(|e| e.cancelled = true);
            if should_open(&ev.player, &key) {
                open_filter_gui(&ev.player, key).await;
            }
        }
    }
}

fn apply_held_upgrade(key: &PosKey, kind: PipeKind, held: &str) -> bool {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let node = st
            .pipes
            .entry(key.clone())
            .or_insert_with(|| PipeNode::new(kind));
        apply_upgrade(node, held)
    })
}

async fn consume_upgrade(player: &Player, id: &str) {
    let inv = player.get_inventory();
    let mut contents = inv.get_storage_contents();
    for cell in &mut contents {
        if let Some(it) = cell {
            let name = stack::normalize(&it.get_registry_key().await);
            if name == id {
                let c = it.get_count().await;
                if c <= 1 {
                    *cell = None;
                } else {
                    it.set_count(c - 1).await;
                }
                break;
            }
        }
    }
    inv.set_storage_contents(contents).await;
}

fn should_open(player: &Player, key: &PosKey) -> bool {
    let id = player.get_id();
    let pid = (id.high, id.low);
    let now = std::time::Instant::now();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let recent = st
            .recent_opens
            .get(&pid)
            .is_some_and(|(k, at)| k == key && now.duration_since(*at) < OPEN_DEDUPE);
        st.recent_opens.insert(pid, (key.clone(), now));
        !recent
    })
}

async fn open_filter_gui(player: &Player, key: PosKey) {
    let gui = Gui::new(Screen::Generic9x3, TextComponent::text("Pipe Filter"));
    gui.set_allow_grab_items(true).await;
    gui.set_allow_put_items(true).await;
    let inv = gui.get_inventory().await;
    render_filter(&inv, &key).await;
    let screen_id = player.open_gui(gui).await;
    let id = player.get_id();
    STATE.with(|s| {
        s.borrow_mut()
            .sessions
            .insert((id.high, id.low, screen_id), Session { key, inv });
    });
}

async fn render_filter(inv: &Inventory, key: &PosKey) {
    let (filters, mode, redstone) = STATE.with(|s| {
        s.borrow().pipes.get(key).map_or(
            (
                vec![None; 9],
                FilterMode::Block,
                RedstoneMode::OffWhenPowered,
            ),
            |n| (n.filters.clone(), n.filter_mode, n.redstone),
        )
    });
    for i in 0..9 {
        match filters.get(i).and_then(Clone::clone) {
            Some(item) => {
                inv.set_item(i as u32, Some(ItemStack::new(&item, 1))).await;
            }
            None => inv.set_item(i as u32, None).await,
        }
    }
    let paper = ItemStack::new("minecraft:paper", 1);
    let _ = paper
        .set_typed_component(
            DataComponent::ItemName,
            TypedComponent::StringValue(format!("Mode: {}", mode.as_str())),
        )
        .await;
    inv.set_item(9, Some(paper)).await;
    let torch = ItemStack::new("minecraft:redstone_torch", 1);
    let _ = torch
        .set_typed_component(
            DataComponent::ItemName,
            TypedComponent::StringValue(redstone.display().to_string()),
        )
        .await;
    inv.set_item(10, Some(torch)).await;
}

struct OnClick;
impl EventHandler<InventoryClickEvent> for OnClick {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = ev.player.get_id();
        let skey = (id.high, id.low, ev.screen_id);
        let Some(key) = STATE.with(|s| s.borrow().sessions.get(&skey).map(|x| x.key.clone()))
        else {
            return;
        };
        let _ = event.update(|e| e.cancelled = true);
        if ev.slot == 9 {
            STATE.with(|s| {
                if let Some(n) = s.borrow_mut().pipes.get_mut(&key) {
                    n.filter_mode = n.filter_mode.next();
                }
            });
        } else if ev.slot == 10 {
            STATE.with(|s| {
                if let Some(n) = s.borrow_mut().pipes.get_mut(&key) {
                    n.redstone = n.redstone.next();
                }
            });
        } else if (0..9).contains(&ev.slot) {
            let cursor = match ev.cursor {
                Some(c) if c.get_count().await > 0 => {
                    let name = stack::normalize(&c.get_registry_key().await);
                    (!name.is_empty()).then_some(name)
                }
                _ => None,
            };
            STATE.with(|s| {
                if let Some(n) = s.borrow_mut().pipes.get_mut(&key)
                    && let Some(slot) = n.filters.get_mut(ev.slot as usize)
                {
                    *slot = cursor;
                }
            });
        }
        let session = STATE.with(|s| s.borrow_mut().sessions.remove(&skey));
        if let Some(session) = session {
            render_filter(&session.inv, &key).await;
            STATE.with(|s| s.borrow_mut().sessions.insert(skey, session));
        }
        ev.player.get_inventory().sync();
    }
}

struct OnClose;
impl EventHandler<InventoryCloseEvent> for OnClose {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = ev.player.get_id();
        STATE.with(|s| {
            s.borrow_mut()
                .sessions
                .remove(&(id.high, id.low, ev.screen_id));
        });
    }
}

fn restore(world: &World, pos: BlockPos, key: &PosKey, kind: PipeKind) {
    let missing = STATE.with(|s| !s.borrow().pipes.contains_key(key));
    if !missing {
        return;
    }
    let saved = world
        .get_block_entity_nbt(pos)
        .and_then(|b| nbt::read_string_field(&b, NBT_FIELD))
        .and_then(|t| serde_json::from_str::<Saved>(&t).ok());
    let mut node = PipeNode::new(kind);
    if let Some(sv) = saved {
        for (i, m) in sv.modes.iter().enumerate().take(6) {
            node.modes[i] = SideMode::parse(m);
        }
        node.filters = sv.filters;
        node.filters.resize(9, None);
        node.filter_mode = FilterMode::parse(&sv.filter_mode);
        node.speed = sv.speed;
        node.stack = sv.stack;
        node.energy = sv.energy;
        node.fluid_id = sv.fluid_id;
        node.fluid_mb = sv.fluid_mb;
        node.redstone = RedstoneMode::parse(&sv.redstone);
    }
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.last_saved.insert(key.clone(), saved_from(kind, &node));
        st.pipes.insert(key.clone(), node);
        st.dirty = true;
    });
}

fn saved_from(kind: PipeKind, node: &PipeNode) -> Saved {
    Saved {
        kind: kind.path().to_string(),
        modes: node.modes.iter().map(|m| m.as_str().to_string()).collect(),
        filters: node.filters.clone(),
        filter_mode: node.filter_mode.as_str().to_string(),
        speed: node.speed,
        stack: node.stack,
        energy: node.energy,
        fluid_id: node.fluid_id.clone(),
        fluid_mb: node.fluid_mb,
        redstone: node.redstone.as_str().to_string(),
    }
}

fn rebuild_if_dirty() {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if !st.dirty {
            return;
        }
        let old = std::mem::take(&mut st.networks);
        let new = rebuild(&st.pipes);
        {
            let State {
                pipes,
                pending_fluid,
                ..
            } = &mut *st;
            settle_tanks(pipes, &old, &new, pending_fluid);
        }
        st.index = index_of(&new);
        st.networks = new;
        st.dirty = false;
    });
}

struct OnTick;
impl EventHandler<PluginBlockEntityTickEvent> for OnTick {
    async fn handle(&self, _server: Server, event: EventRef<'_, PluginBlockEntityTickEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(kind) = PipeKind::parse(&ev.type_name) else {
            return;
        };
        let pos = ev.position;
        let key = key_of(&ev.target_world, pos);
        restore(&ev.target_world, pos, &key, kind);
        let needs_power = STATE.with(|s| {
            s.borrow()
                .pipes
                .get(&key)
                .is_some_and(|n| n.redstone != RedstoneMode::Ignore)
        });
        if needs_power {
            refresh_power(&ev.target_world, pos, &key);
        }
        rebuild_if_dirty();
        let leader = STATE.with(|s| {
            let st = s.borrow();
            st.index
                .get(&key)
                .and_then(|i| st.networks.get(*i))
                .is_some_and(|n| n.is_leader(&key))
        });
        if leader {
            tick_network(&ev.target_world, &key).await;
        }
        maybe_save(&ev.target_world, pos, &key, kind);
    }
}

fn maybe_save(world: &World, pos: BlockPos, key: &PosKey, kind: PipeKind) {
    let snap = STATE.with(|s| {
        let mut st = s.borrow_mut();
        let n = st.since_save.entry(key.clone()).or_insert(0);
        *n += 1;
        if *n < 40 {
            return None;
        }
        *n = 0;
        let sv = st.pipes.get(key).map(|node| saved_from(kind, node))?;
        if st.last_saved.get(key) == Some(&sv) {
            return None;
        }
        st.last_saved.insert(key.clone(), sv.clone());
        Some(sv)
    });
    if let Some(sv) = snap {
        let json = serde_json::to_string(&sv).unwrap_or_else(|_| "{}".into());
        let bytes = nbt::write_be(kind.block_id(), NBT_FIELD, &json);
        let _ = world.set_block_entity_nbt(pos, &bytes);
    }
}

async fn tick_network(world: &World, leader: &PosKey) {
    let (kind, extracts, inserts) = STATE.with(|s| {
        let st = s.borrow();
        let Some(&i) = st.index.get(leader) else {
            return (PipeKind::Item, Vec::new(), Vec::new());
        };
        let n = &st.networks[i];
        (n.kind, n.extracts.clone(), n.inserts.clone())
    });
    match kind {
        PipeKind::Item => tick_items(world, leader, &extracts, &inserts).await,
        PipeKind::Fluid => tick_fluids(world, leader, &extracts, &inserts).await,
        PipeKind::Energy => tick_energy(world, &extracts, &inserts).await,
    }
}

fn node_allows(key: &PosKey, item: &str) -> bool {
    STATE.with(|s| {
        s.borrow()
            .pipes
            .get(key)
            .is_none_or(|n| filter::allows(&filter::compact(&n.filters), n.filter_mode, item))
    })
}

fn item_rate(key: &PosKey) -> u8 {
    STATE.with(|s| s.borrow().pipes.get(key).map_or(1, PipeNode::item_rate))
}

async fn tick_items(
    world: &World,
    leader: &PosKey,
    extracts: &[pipe::Endpoint],
    inserts: &[pipe::Endpoint],
) {
    if extracts.is_empty() || inserts.is_empty() {
        return;
    }
    let uuid = world_key(world);
    let start = STATE.with(|s| {
        let st = s.borrow();
        st.index
            .get(leader)
            .and_then(|i| st.networks.get(*i).map(|n| n.rr))
            .unwrap_or(0)
    });
    for ex in extracts {
        if !extract_enabled(world, &ex.pipe) {
            continue;
        }
        let rate = item_rate(&ex.pipe);
        let Some(stack) = pull_item(world, &uuid, &ex.neighbor, &ex.pipe, ex.side, rate).await
        else {
            continue;
        };
        if !node_allows(&ex.pipe, &stack.item) {
            let _ = push_item(world, &uuid, &ex.neighbor, &stack).await;
            continue;
        }
        let mut left = stack.count;
        let n = inserts.len().max(1);
        for k in 0..n {
            if left == 0 {
                break;
            }
            let ins = &inserts[(start + k) % n];
            if ins.neighbor == ex.neighbor {
                continue;
            }
            if !node_allows(&ins.pipe, &stack.item) {
                continue;
            }
            left = push_item(world, &uuid, &ins.neighbor, &Stack::new(&stack.item, left)).await;
        }
        if left > 0 {
            let _ = push_item(world, &uuid, &ex.neighbor, &Stack::new(&stack.item, left)).await;
        }
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            if let Some(&i) = st.index.get(leader)
                && let Some(net) = st.networks.get_mut(i)
            {
                net.rr = net.rr.wrapping_add(1);
            }
        });
    }
}

fn is_iron_chest(world: &World, pos: BlockPos) -> bool {
    world
        .get_block_state(pos)
        .block_name
        .starts_with("ironchests:")
}

async fn pull_item(
    world: &World,
    uuid: &str,
    pos: &PosKey,
    pipe: &PosKey,
    side: usize,
    rate: u8,
) -> Option<Stack> {
    let at = bp(pos);
    if world.get_block_state(at).is_air {
        return None;
    }
    if is_iron_chest(world, at) {
        return chests_extract(uuid, at, None, rate).await;
    }
    let inv = world.get_block_entity(at).and_then(container_inv)?;
    let size = inv.get_size();
    let face = container_face(PosKey::opposite(side));
    let sided = inv.is_sided();
    let slots: Vec<u32> = if sided {
        inv.slots_for_face(face)
    } else {
        (0..size).collect()
    };
    for slot in slots {
        let Some(item) = inv.get_item(slot) else {
            continue;
        };
        let name = stack::normalize(&item.get_registry_key().await);
        if name.is_empty() || !node_allows(pipe, &name) {
            continue;
        }
        if sided
            && !inv
                .can_take_item_through_face(slot, item.clone().await, face)
                .await
        {
            continue;
        }
        let have = item.get_count().await;
        let n = have.min(rate);
        let remain = have - n;
        if remain == 0 {
            inv.set_item(slot, None).await;
        } else {
            item.set_count(remain).await;
            inv.set_item(slot, Some(item)).await;
        }
        return Some(Stack::new(name, n));
    }
    None
}

async fn push_item(world: &World, uuid: &str, pos: &PosKey, stack: &Stack) -> u8 {
    let at = bp(pos);
    if world.get_block_state(at).is_air {
        return stack.count;
    }
    if is_iron_chest(world, at) {
        let inserted = chests_insert(uuid, at, &stack.item, stack.count).await;
        return stack.count.saturating_sub(inserted);
    }
    let Some(inv) = world.get_block_entity(at).and_then(container_inv) else {
        return stack.count;
    };
    let leftover = inv.add_item(ItemStack::new(&stack.item, stack.count)).await;
    match leftover {
        Some(s) => s.get_count().await,
        None => 0,
    }
}

fn container_inv(be: BlockEntityType) -> Option<Inventory> {
    match be {
        BlockEntityType::ChestBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::TrappedChestBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::BarrelBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::HopperBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::DispenserBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::DropperBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::ShulkerBoxBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::FurnaceBlockEntity(c) => Some(c.get_container().get_inventory()),
        BlockEntityType::ContainerBlockEntity(c) => Some(c.get_inventory()),
        _ => None,
    }
}

async fn chests_insert(world: &str, at: BlockPos, item: &str, count: u8) -> u8 {
    let req = InvInsert {
        at: InvAt {
            world: world.into(),
            x: at.x,
            y: at.y,
            z: at.z,
        },
        item: item.into(),
        count,
    };
    let Ok(bytes) = encode_request("ironchests.inv.insert", &req) else {
        return 0;
    };
    match ipc_send(IRONCHESTS_PLUGIN, bytes).await {
        Ok(resp) => decode_ok::<u8>(&resp).unwrap_or(0),
        Err(()) => 0,
    }
}

async fn chests_extract(world: &str, at: BlockPos, item: Option<&str>, count: u8) -> Option<Stack> {
    let peek = InvAt {
        world: world.into(),
        x: at.x,
        y: at.y,
        z: at.z,
    };
    let Ok(bytes) = encode_request("ironchests.inv.peek", &peek) else {
        return None;
    };
    let present = match ipc_send(IRONCHESTS_PLUGIN, bytes).await {
        Ok(resp) => decode_ok::<InvPeek>(&resp).ok().is_some_and(|p| p.present),
        Err(()) => false,
    };
    if !present {
        return None;
    }
    let req = InvExtract {
        at: peek,
        item: item.map(str::to_string),
        count,
    };
    let Ok(bytes) = encode_request("ironchests.inv.extract", &req) else {
        return None;
    };
    match ipc_send(IRONCHESTS_PLUGIN, bytes).await {
        Ok(resp) => decode_ok::<Option<Stack>>(&resp).ok().flatten(),
        Err(()) => None,
    }
}

async fn ipc_send(plugin: &str, bytes: Vec<u8>) -> core::result::Result<Vec<u8>, ()> {
    match pumpkin_plugin_api::host::ipc::send_ipc_message(plugin.to_string(), bytes).await {
        Ok(Ok(resp)) => Ok(resp),
        _ => Err(()),
    }
}

fn neighbour_view(world: &World, pos: BlockPos) -> (String, i32, bool) {
    let st = world.get_block_state(pos);
    let level = st
        .properties
        .iter()
        .find(|(k, _)| k == "level")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(3);
    (st.block_name, level, st.is_air)
}

fn cauldron_level(world: &World, pos: BlockPos) -> (String, i32) {
    let (name, level, _) = neighbour_view(world, pos);
    (name, level)
}

async fn set_cauldron(world: &World, pos: BlockPos, name: &str, level: i32) {
    let props = if name.contains("water_cauldron") {
        vec![("level".into(), level.max(1).to_string())]
    } else {
        Vec::new()
    };
    if let Some(id) = world_host::resolve_block_state(name, &props) {
        world
            .set_block_state(pos, id, BlockFlags::NOTIFY_LISTENERS)
            .await;
    } else {
        let _ = world
            .set_block_by_name(pos, name.to_string(), BlockFlags::NOTIFY_LISTENERS)
            .await;
    }
}

fn fluid_walk(leader: &PosKey) -> Vec<PosKey> {
    STATE.with(|s| {
        let st = s.borrow();
        st.index
            .get(leader)
            .and_then(|i| st.networks.get(*i))
            .map(|n| n.fluid_walk().to_vec())
            .unwrap_or_default()
    })
}

fn settle_held_fluid(leader: &PosKey) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let State {
            pipes,
            pending_fluid,
            ..
        } = &mut *st;
        settle_pending(pipes, pending_fluid, leader);
    });
}

fn leader_present(leader: &PosKey) -> bool {
    STATE.with(|s| s.borrow().pipes.contains_key(leader))
}

fn room_in(walk: &[PosKey], fid: Option<&str>) -> i64 {
    STATE.with(|s| {
        let pipes = &s.borrow().pipes;
        match fid {
            Some(id) => network_room_for(pipes, walk, id),
            None => network_room(pipes, walk),
        }
    })
}

fn hold_rest(leader: &PosKey, walk: &[PosKey], fid: &str, rest: i64) {
    STATE.with(|s| {
        hold_pending(&mut s.borrow_mut().pending_fluid, walk, leader, fid, rest);
    });
}

async fn tick_fluids(
    world: &World,
    leader: &PosKey,
    extracts: &[pipe::Endpoint],
    inserts: &[pipe::Endpoint],
) {
    let uuid = world_key(world);
    settle_held_fluid(leader);
    let walk = fluid_walk(leader);
    let Some(rate) = STATE.with(|s| s.borrow().pipes.get(leader).map(PipeNode::fluid_rate)) else {
        return;
    };
    for ex in extracts {
        if !extract_enabled(world, &ex.pipe) {
            continue;
        }
        // Leader gone mid-tick: skip. Room is the whole connected network.
        if !leader_present(leader) || room_in(&walk, None) <= 0 {
            continue;
        }
        let at = bp(&ex.neighbor);
        let (name, level, air) = neighbour_view(world, at);
        if let Some((fid, _)) = fluid::from_cauldron(&name, level) {
            if !node_allows(&ex.pipe, fid) {
                continue;
            }
            let want = rate.min(room_in(&walk, Some(fid)));
            let Some((new_block, new_level, took)) = fluid::extract_cauldron(&name, level, want)
            else {
                continue;
            };
            set_cauldron(world, at, new_block, new_level).await;
            let leftover = STATE
                .with(|s| home_extracted_fluid_in(&mut s.borrow_mut().pipes, &walk, fid, took));
            if leftover > 0 {
                let (name, level) = cauldron_level(world, at);
                let (change, rest) = fluid::reverse_into_cauldron(&name, level, fid, leftover);
                if let Some((nb, nl)) = change {
                    set_cauldron(world, at, nb, nl).await;
                }
                hold_rest(leader, &walk, fid, rest);
            }
            continue;
        }
        if air {
            continue;
        }
        if !leader_present(leader) {
            continue;
        }
        let filter: Option<String> =
            STATE.with(|s| network_fluid_id_in(&s.borrow().pipes, &walk).map(str::to_string));
        let room = room_in(&walk, filter.as_deref());
        let want = rate.min(room);
        if want <= 0 {
            continue;
        }
        let Ok(sim) = tanks::extract_at(&uuid, at, filter.as_deref(), want, true).await else {
            continue;
        };
        // Leader can vanish during the simulate await: skip the commit extract
        // instead of pulling with a None filter into a gone network.
        if !leader_present(leader) {
            continue;
        }
        let room = room_in(&walk, Some(&sim.fluid));
        let take = sim.amount.min(want).min(room);
        if take <= 0 || !node_allows(&ex.pipe, &sim.fluid) {
            continue;
        }
        let Ok(got) = tanks::extract_at(&uuid, at, Some(&sim.fluid), take, false).await else {
            continue;
        };
        if got.amount > 0 {
            let leftover = STATE.with(|s| {
                home_extracted_fluid_in(&mut s.borrow_mut().pipes, &walk, &got.fluid, got.amount)
            });
            if leftover > 0 {
                let accepted = tanks::insert_at(&uuid, at, &got.fluid, leftover, false).await;
                hold_rest(
                    leader,
                    &walk,
                    &got.fluid,
                    fluid::unaccepted(leftover, &accepted),
                );
            }
        }
    }
    let Some(fid) =
        STATE.with(|s| network_fluid_id_in(&s.borrow().pipes, &walk).map(str::to_string))
    else {
        return;
    };
    let mut left =
        STATE.with(|s| reserve_insert_fluid_in(&mut s.borrow_mut().pipes, &walk, &fid, rate));
    if left <= 0 {
        return;
    }
    for ins in inserts {
        if left <= 0 {
            break;
        }
        if extracts.iter().any(|e| e.neighbor == ins.neighbor) {
            continue;
        }
        if !node_allows(&ins.pipe, &fid) {
            continue;
        }
        let at = bp(&ins.neighbor);
        let (name, level, air) = neighbour_view(world, at);
        if let Some((nb, nl, used)) = fluid::insert_cauldron(&name, level, &fid, left) {
            set_cauldron(world, at, nb, nl).await;
            left -= used.clamp(0, left);
            continue;
        }
        if air {
            continue;
        }
        if let Ok(used) = tanks::insert_at(&uuid, at, &fid, left, false).await {
            left -= used.clamp(0, left);
        }
    }
    if left > 0 {
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            let State {
                pipes,
                pending_fluid,
                ..
            } = &mut *st;
            let _ = account_extract_in(pipes, pending_fluid, leader, &walk, &fid, left, 0);
        });
    }
}

async fn tick_energy(world: &World, extracts: &[pipe::Endpoint], inserts: &[pipe::Endpoint]) {
    let uuid = world_key(world);
    for ex in extracts {
        if !extract_enabled(world, &ex.pipe) {
            continue;
        }
        let rate = STATE.with(|s| {
            s.borrow()
                .pipes
                .get(&ex.pipe)
                .map_or(40, PipeNode::energy_rate)
        });
        let from = bp(&ex.neighbor);
        if world.get_block_state(from).is_air {
            continue;
        }
        let got = pf::take_at(&uuid, from, rate).await;
        if got <= 0 {
            continue;
        }
        let mut left = got;
        for ins in inserts {
            if left <= 0 {
                break;
            }
            if ins.neighbor == ex.neighbor {
                continue;
            }
            let to = bp(&ins.neighbor);
            if world.get_block_state(to).is_air {
                continue;
            }
            left -= pf::give_at(&uuid, to, left).await;
        }
        if left > 0 {
            let _ = pf::give_at(&uuid, from, left).await;
        }
    }
}

struct OnJoin;
impl EventHandler<PlayerJoinEvent> for OnJoin {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let (sha1, url) =
            STATE.with(|s| (s.borrow().pack_sha1.clone(), s.borrow().pack_url.clone()));
        if sha1.is_empty() || url.is_empty() {
            return;
        }
        let Some(java) = ev.player.as_java() else {
            return;
        };
        let mut id = ev.player.get_id();
        id.high ^= 0x5049_5045_5A00_0001;
        java.send_resource_pack(pumpkin_plugin_api::player::JavaResourcePack {
            id,
            url,
            hash: sha1,
            forced: false,
            prompt_message: Some(TextComponent::text("Pipez textures")),
        })
        .await;
    }
}

struct KitCmd;
impl CommandHandler for KitCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> core::result::Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            return Err(CommandError::CommandFailed(TextComponent::text(
                "players only",
            )));
        };
        let inv = player.get_inventory();
        for k in PipeKind::ALL {
            let _ = inv.give_item(ItemStack::new(k.block_id(), 16), true).await;
        }
        for i in ITEMS {
            let _ = inv.give_item(ItemStack::new(i.id, 1), true).await;
        }
        sender.send_message(TextComponent::text(
            "Pipez kit: item/fluid/energy pipes, wrench, filters, upgrades.",
        ));
        Ok(1)
    }
}

pumpkin_plugin_api::register_plugin!(PipesPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_saved_json_defaults_redstone_off_when_powered() {
        let sv: Saved = serde_json::from_str(
            r#"{"kind":"item_pipe","modes":[],"filters":[],"filter_mode":"block","speed":0,"stack":0,"energy":0,"fluid_id":null,"fluid_mb":0}"#,
        )
        .unwrap();
        assert_eq!(
            RedstoneMode::parse(&sv.redstone),
            RedstoneMode::OffWhenPowered
        );
    }
}

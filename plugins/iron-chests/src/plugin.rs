//! Host wiring (wasm only).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::data_components::DataComponent;
use pumpkin_plugin_api::events::{
    BlockBreakEvent, BlockPlaceEvent, EventHandler, EventRef, InventoryClickEvent,
    InventoryCloseEvent, PlayerInteractEvent, PlayerJoinEvent, PlayerLeaveEvent,
    PluginBlockEntityTickEvent,
};
use pumpkin_plugin_api::gui::Gui;
use pumpkin_plugin_api::host::block_content::{
    self, BlockDefinition, BlockDrops, BlockProperty, BlockShape, PropertyKind, PropertyValue,
};
use pumpkin_plugin_api::host::block_placement::{self, PlacementRule, PlacementSource};
use pumpkin_plugin_api::host::command::{
    Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
};
use pumpkin_plugin_api::host::event::EventPriority;
use pumpkin_plugin_api::host::item_content::{self, ItemDefinition};
use pumpkin_plugin_api::inventory::Inventory;
use pumpkin_plugin_api::item_stack::TypedComponent;
use pumpkin_plugin_api::permissions;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::plugin_block_entity;
use pumpkin_plugin_api::resource_pack;
use pumpkin_plugin_api::world::{BlockFlags, BlockPos, World};
use pumpkin_plugin_api::{
    Context, Ingredient, ItemStack, Plugin, PluginMetadata, Result, Screen, Server,
    ShapedRecipeBuilder, TextComponent,
    block_entity::BlockEntityType,
    common::{ClickType, Hand},
    events_wit::InteractAction,
};
use tech_common::chest::{
    self, FACINGS, NBT_FIELD, OPEN_PROP, PAGE_CONTROL_SLOT, PAGE_SLOTS, Saved, Tier, UPGRADES,
    Upgrade, lid_open, open_from_props, page_range, state_offset,
};
use tech_common::host;
use tech_common::ipc::{
    IRONCHESTS_PLUGIN, InvAt, InvExtract, InvInsert, InvPeek, decode_request, encode_err, encode_ok,
};
use tech_common::pos::PosKey;
use tech_common::stack::{self, Stack};
use tech_common::{global_state, nbt};

use crate::pack;

const OPEN_DEDUPE: std::time::Duration = std::time::Duration::from_millis(400);

#[derive(Clone, Copy)]
struct BlockIds {
    base: u32,
    count: u32,
}

#[derive(Clone)]
struct Chest {
    tier: Tier,
    slots: Vec<Option<Stack>>,
    restored: bool,
    since_save: u32,
    saved: Option<Saved>,
    page: usize,
    dirty: bool,
}

impl Chest {
    fn new(tier: Tier) -> Self {
        Self {
            tier,
            slots: vec![None; tier.slots()],
            restored: false,
            since_save: 0,
            saved: None,
            page: 0,
            dirty: true,
        }
    }
}

struct Session {
    key: PosKey,
    inv: Rc<Inventory>,
}

#[derive(Default)]
struct State {
    blocks: HashMap<&'static str, BlockIds>,
    chests: HashMap<PosKey, Chest>,
    sessions: HashMap<(u64, u64, u8), Session>,
    recent_opens: HashMap<(u64, u64), (PosKey, std::time::Instant)>,
    pack_sha1: String,
    pack_url: String,
}

global_state! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

struct IronChestsPlugin;

impl Plugin for IronChestsPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: IRONCHESTS_PLUGIN.into(),
            version: crate::VERSION.into(),
            authors: vec!["PumpkinSlop".into()],
            description: "Iron Chests: larger chests and upgrades.".into(),
            dependencies: vec![],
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
        for (id, out, count, rows, keys) in chest::RECIPES {
            let mut b = ShapedRecipeBuilder::new(*id, ItemStack::new(out, *count))
                .pattern(rows.iter().copied());
            for (c, item) in *keys {
                b = b.key(*c, Ingredient::item(*item));
            }
            match b.register_to_context(&context).await {
                Ok(()) => recipes += 1,
                Err(e) => tracing::warn!(id, error = ?e, "ironchests recipe failed"),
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
        context.register_event_handler::<PlayerLeaveEvent, _>(
            OnLeave,
            EventPriority::Normal,
            false,
        );
        let kit = Command::new(&["ironchests".to_string()], "Iron Chests")
            .then(CommandNode::literal("kit").execute(KitCmd));
        if let Err(e) = context.register_permission(&pumpkin_plugin_api::permission::Permission {
            node: "ironchests:ironchests.command".to_owned(),
            description: "Use /ironchests".to_owned(),
            default: pumpkin_plugin_api::permission::PermissionDefault::Op(
                pumpkin_plugin_api::permission::PermissionLevel::Two,
            ),
            children: Vec::new(),
        }) {
            tracing::warn!("ironchests register permission failed: {e}");
        }
        context
            .register_command(kit, "ironchests.command".to_owned())
            .await;
        tracing::info!(recipes, "ironchests loaded");
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        Ok(())
    }

    async fn handle_ipc_message(
        &self,
        _sender: pumpkin_plugin_api::PluginId,
        message: pumpkin_plugin_api::IpcMessage,
    ) -> core::result::Result<pumpkin_plugin_api::IpcMessage, String> {
        handle_inv_ipc(&message)
    }
}

fn handle_inv_ipc(message: &[u8]) -> core::result::Result<Vec<u8>, String> {
    let (route, body) = decode_request(message)?;
    match route.as_str() {
        "ironchests.inv.peek" => {
            let at: InvAt = serde_json::from_value(body).map_err(|e| e.to_string())?;
            let peek = STATE.with(|s| {
                s.borrow().chests.get(&pos_from_at(&at)).map_or(
                    InvPeek {
                        present: false,
                        size: 0,
                    },
                    |c| InvPeek {
                        present: true,
                        size: c.slots.len() as u32,
                    },
                )
            });
            encode_ok(&peek)
        }
        "ironchests.inv.insert" => {
            let req: InvInsert = serde_json::from_value(body).map_err(|e| e.to_string())?;
            let inserted = STATE.with(|s| {
                let mut st = s.borrow_mut();
                let Some(c) = st.chests.get_mut(&pos_from_at(&req.at)) else {
                    return 0u8;
                };
                let left = stack::insert(&mut c.slots, &Stack::new(&req.item, req.count));
                if left < req.count {
                    c.dirty = true;
                }
                req.count.saturating_sub(left)
            });
            encode_ok(&inserted)
        }
        "ironchests.inv.extract" => {
            let req: InvExtract = serde_json::from_value(body).map_err(|e| e.to_string())?;
            let took = STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.chests.get_mut(&pos_from_at(&req.at)).and_then(|c| {
                    let got = stack::extract(&mut c.slots, req.item.as_deref(), req.count);
                    if got.is_some() {
                        c.dirty = true;
                    }
                    got
                })
            });
            encode_ok(&took)
        }
        other => Ok(encode_err(&format!("unknown route {other}"))),
    }
}

fn pos_from_at(at: &InvAt) -> PosKey {
    PosKey::new(&at.world, at.x, at.y, at.z)
}

fn world_key(world: &World) -> String {
    world.get_uuid().to_string()
}

fn key_of(world: &World, pos: BlockPos) -> PosKey {
    PosKey::new(world_key(world), pos.x, pos.y, pos.z)
}

fn pos_of(key: &PosKey) -> BlockPos {
    BlockPos {
        x: key.x,
        y: key.y,
        z: key.z,
    }
}

fn viewers_of(st: &State, key: &PosKey) -> usize {
    st.sessions.values().filter(|s| s.key == *key).count()
}

fn is_open(world: &World, pos: BlockPos) -> bool {
    open_from_props(&world.get_block_state(pos).properties)
}

async fn set_lid(world: &World, key: &PosKey, open: bool) {
    if world_key(world) != key.world {
        return;
    }
    let pos = pos_of(key);
    let Some(tier) = tier_at(world, pos) else {
        return;
    };
    let facing = facing_index(world, pos);
    let Some(ids) = STATE.with(|s| s.borrow().blocks.get(tier.path()).copied()) else {
        return;
    };
    let id = ids.base + state_offset(facing, open);
    if u32::from(world.get_block_state_id(pos)) == id {
        return;
    }
    world
        .set_block_state(pos, id as u16, BlockFlags::NOTIFY_LISTENERS)
        .await;
}

async fn sync_lid(world: &World, key: &PosKey) {
    let want = STATE.with(|s| lid_open(viewers_of(&s.borrow(), key)));
    set_lid(world, key, want).await;
}

fn definition(tier: Tier) -> BlockDefinition {
    BlockDefinition {
        key: tier.block_id().into(),
        properties: vec![
            BlockProperty {
                name: "facing".into(),
                kind: PropertyKind::Enumeration(FACINGS.iter().map(|f| (*f).into()).collect()),
            },
            BlockProperty {
                name: OPEN_PROP.into(),
                kind: PropertyKind::Boolean,
            },
        ],
        default_state: vec![
            PropertyValue {
                name: "facing".into(),
                value: "north".into(),
            },
            PropertyValue {
                name: OPEN_PROP.into(),
                value: "false".into(),
            },
        ],
        hardness: tier.strength().0,
        blast_resistance: tier.strength().1,
        requires_correct_tool: false,
        sound_type: tier.sound().into(),
        luminance: 0,
        can_occlude: false,
        replaceable: false,
        map_color: 0,
        collision_shape: BlockShape::FullCube,
        selection_shape: BlockShape::FullCube,
        shape_parts: vec![],
        connect_rules: vec![],
        drops: BlockDrops::SelfItem,
        tags: vec!["minecraft:mineable/pickaxe".into()],
    }
}

fn register_content() -> Result<()> {
    for t in Tier::ALL {
        block_content::register_block(&definition(t))
            .map_err(|e| format!("block {}: {e}", t.path()))?;
        block_placement::set_block_placement_rules(
            t.block_id(),
            &[PlacementRule {
                property: "facing".into(),
                source: PlacementSource::HorizontalFacing,
                opposite: true,
            }],
        )
        .map_err(|e| format!("placement {}: {e}", t.path()))?;
        plugin_block_entity::register_type(t.block_id(), true)
            .map_err(|e| format!("be {}: {e}", t.path()))?;
        item_content::register_item(&ItemDefinition {
            key: t.block_id().into(),
            components: vec![],
            max_stack_size: None,
        })
        .map_err(|e| format!("item {}: {e}", t.path()))?;
        block_content::set_block_item(t.block_id(), t.block_id())
            .map_err(|e| format!("block item {}: {e}", t.path()))?;
    }
    for u in UPGRADES {
        item_content::register_item(&ItemDefinition {
            key: u.id.into(),
            components: vec![],
            max_stack_size: None,
        })
        .map_err(|e| format!("item {}: {e}", u.path))?;
    }
    let entries = block_content::get_registered_blocks();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        for t in Tier::ALL {
            let entry = entries
                .iter()
                .find(|e| e.key == t.block_id())
                .ok_or_else(|| format!("{} missing after registration", t.path()))?;
            st.blocks.insert(
                t.path(),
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
    tracing::info!(sha1 = %built.sha1, url = %built.url, "ironchests pack built");
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.pack_sha1 = built.sha1;
        st.pack_url = built.url;
    });
    Ok(())
}

fn tier_at(world: &World, pos: BlockPos) -> Option<Tier> {
    let id = world.get_block_state_id(pos) as u32;
    STATE.with(|s| {
        let st = s.borrow();
        for t in Tier::ALL {
            if let Some(b) = st.blocks.get(t.path())
                && b.count > 0
                && id >= b.base
                && id < b.base + b.count
            {
                return Some(t);
            }
        }
        None
    })
}

fn facing_index(world: &World, pos: BlockPos) -> usize {
    let state = world.get_block_state(pos);
    state
        .properties
        .iter()
        .find(|(k, _)| k == "facing")
        .and_then(|(_, v)| FACINGS.iter().position(|f| *f == v.as_str()))
        .unwrap_or(0)
}

fn track(world: &World, pos: BlockPos, tier: Tier) {
    let key = key_of(world, pos);
    STATE.with(|s| {
        s.borrow_mut()
            .chests
            .entry(key)
            .or_insert_with(|| Chest::new(tier));
    });
}

struct OnPlace;
impl EventHandler<BlockPlaceEvent> for OnPlace {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(tier) = Tier::parse(&ev.block_placed) else {
            return;
        };
        if ev.cancelled {
            return;
        }
        let _ = ev
            .target_world
            .set_plugin_block_entity(ev.block_pos, tier.block_id());
        track(&ev.target_world, ev.block_pos, tier);
        STATE.with(|s| {
            if let Some(c) = s
                .borrow_mut()
                .chests
                .get_mut(&key_of(&ev.target_world, ev.block_pos))
            {
                c.restored = true;
            }
        });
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
        if let Some(tier) =
            tier_at(&ev.target_world, ev.block_pos).or_else(|| Tier::parse(&ev.block))
        {
            track(&ev.target_world, ev.block_pos, tier);
            restore_saved(&ev.target_world, ev.block_pos, &key);
        }
        let removed = STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.sessions.retain(|_, sess| sess.key != key);
            st.chests.remove(&key)
        });
        // Always drop contents. Creative / SKIP_DROPS still deletes the block
        // entity; never throw the inventory away.
        if let Some(chest) = removed {
            let at = (
                f64::from(ev.block_pos.x) + 0.5,
                f64::from(ev.block_pos.y) + 0.5,
                f64::from(ev.block_pos.z) + 0.5,
            );
            for slot in chest.slots.into_iter().flatten() {
                let _ = ev
                    .target_world
                    .drop_item_naturally(at, ItemStack::new(&slot.item, slot.count))
                    .await;
            }
        }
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
        if let Some(held) = ev.player.get_inventory().get_item_in_hand(ev.hand) {
            let id = held.get_registry_key().await;
            if let Some(up) = chest::upgrade_by_id(&id)
                && try_upgrade(&ev.player, &ev.target_world, pos, up, ev.hand, &id).await
            {
                let _ = event.update(|e| e.cancelled = true);
                return;
            }
        }
        let Some(tier) = tier_at(&ev.target_world, pos) else {
            return;
        };
        if ev.player.is_sneaking() {
            return;
        }
        let _ = event.update(|e| e.cancelled = true);
        let _ = ev
            .target_world
            .set_plugin_block_entity(pos, tier.block_id());
        track(&ev.target_world, pos, tier);
        let key = key_of(&ev.target_world, pos);
        restore_saved(&ev.target_world, pos, &key);
        if should_open(&ev.player, &key) {
            open_screen(&ev.player, key, tier).await;
        }
    }
}

async fn try_upgrade(
    player: &Player,
    world: &World,
    pos: BlockPos,
    up: Upgrade,
    hand: Hand,
    held_id: &str,
) -> bool {
    let vanilla = world.get_block_state(pos);
    let vanilla_id = vanilla.block_name.clone();
    if up.from.matches(&vanilla_id) {
        let items = read_vanilla_slots(world, pos).await;
        // Clear before swap so the host does not also drop these stacks.
        // If place fails the vanilla chest is still there — write them back.
        clear_vanilla_slots(world, pos).await;
        let facing = facing_index(world, pos);
        let placed = place_tier(world, pos, up.to, facing).await;
        let (plugin_items, restore) = chest::vanilla_upgrade_destination(placed, items);
        if !placed {
            write_vanilla_slots(world, pos, &restore).await;
            return false;
        }
        let key = key_of(world, pos);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            let mut c = Chest::new(up.to);
            c.slots = chest::resize(plugin_items, up.to.slots());
            c.restored = true;
            st.chests.insert(key, c);
        });
        consume_one(player, hand, held_id).await;
        player.send_system_message(TextComponent::text(up.to.display()), true);
        return true;
    }
    let Some(from) = tier_at(world, pos) else {
        return false;
    };
    if !matches!(up.from, chest::UpgradeFrom::Tier(t) if t == from) {
        return false;
    }
    let facing = facing_index(world, pos);
    let key = key_of(world, pos);
    restore_saved(world, pos, &key);
    if !place_tier(world, pos, up.to, facing).await {
        return false;
    }
    STATE.with(|s| {
        if let Some(c) = s.borrow_mut().chests.get_mut(&key) {
            c.tier = up.to;
            c.slots = chest::resize(std::mem::take(&mut c.slots), up.to.slots());
            c.page = 0;
            c.saved = None;
            c.dirty = true;
        }
    });
    consume_one(player, hand, held_id).await;
    player.send_system_message(TextComponent::text(up.to.display()), true);
    true
}

async fn place_tier(world: &World, pos: BlockPos, tier: Tier, facing: usize) -> bool {
    let Some(ids) = STATE.with(|s| s.borrow().blocks.get(tier.path()).copied()) else {
        return false;
    };
    let open = is_open(world, pos);
    let id = ids.base + state_offset(facing, open);
    world
        .set_block_state(
            pos,
            id as u16,
            BlockFlags::NOTIFY_LISTENERS | BlockFlags::NOTIFY_NEIGHBORS,
        )
        .await;
    let _ = world.set_plugin_block_entity(pos, tier.block_id());
    true
}

async fn clear_vanilla_slots(world: &World, pos: BlockPos) {
    if let Some(inv) = world.get_block_entity(pos).and_then(container_inv) {
        inv.clear().await;
    }
}

async fn write_vanilla_slots(world: &World, pos: BlockPos, items: &[Option<Stack>]) {
    let Some(inv) = world.get_block_entity(pos).and_then(container_inv) else {
        return;
    };
    let size = inv.get_size() as usize;
    for (i, slot) in items.iter().take(size).enumerate() {
        match slot {
            Some(s) => {
                inv.set_item(i as u32, Some(ItemStack::new(&s.item, s.count)))
                    .await;
            }
            None => inv.set_item(i as u32, None).await,
        }
    }
}

async fn read_vanilla_slots(world: &World, pos: BlockPos) -> Vec<Option<Stack>> {
    let Some(inv) = world.get_block_entity(pos).and_then(container_inv) else {
        return Vec::new();
    };
    let size = inv.get_size();
    let mut out = Vec::with_capacity(size as usize);
    for i in 0..size {
        match inv.get_item(i) {
            Some(item) => {
                let name = stack::normalize(&item.get_registry_key().await);
                let count = item.get_count().await;
                if name.is_empty() || count == 0 {
                    out.push(None);
                } else {
                    out.push(Some(Stack::new(name, count)));
                }
            }
            None => out.push(None),
        }
    }
    out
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

async fn consume_one(player: &Player, hand: Hand, id: &str) {
    let inv = player.get_inventory();
    let Some(item) = inv.get_item_in_hand(hand) else {
        return;
    };
    let name = stack::normalize(&item.get_registry_key().await);
    if name != stack::normalize(id) {
        return;
    }
    match chest::consume_one_count(item.get_count().await) {
        None => inv.set_item_in_hand(hand, None).await,
        Some(n) => {
            item.set_count(n).await;
            inv.set_item_in_hand(hand, Some(item)).await;
        }
    }
}

fn should_open(player: &Player, key: &PosKey) -> bool {
    let id = player.get_id();
    let pid = (id.high, id.low);
    let now = std::time::Instant::now();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let viewing = st
            .sessions
            .iter()
            .any(|(k, sess)| k.0 == pid.0 && k.1 == pid.1 && sess.key == *key);
        let recent = st
            .recent_opens
            .get(&pid)
            .is_some_and(|(k, at)| k == key && now.duration_since(*at) < OPEN_DEDUPE);
        st.recent_opens.insert(pid, (key.clone(), now));
        !viewing && !recent
    })
}

fn screen_for(tier: Tier) -> Screen {
    match tier.gui_rows() {
        1 => Screen::Generic9x1,
        2 => Screen::Generic9x2,
        3 => Screen::Generic9x3,
        4 => Screen::Generic9x4,
        5 => Screen::Generic9x5,
        _ => Screen::Generic9x6,
    }
}

fn top_slots(tier: Tier) -> u32 {
    if tier.paged() {
        54
    } else {
        tier.slots() as u32
    }
}

async fn open_screen(player: &Player, key: PosKey, tier: Tier) {
    let title = if tier.paged() {
        let page = STATE.with(|s| s.borrow().chests.get(&key).map_or(0, |c| c.page));
        format!("{} ({}/{})", tier.display(), page + 1, tier.page_count())
    } else {
        tier.display().to_string()
    };
    let gui = Gui::new(screen_for(tier), TextComponent::text(&title));
    gui.set_allow_grab_items(true).await;
    gui.set_allow_put_items(true).await;
    let inv = gui.get_inventory().await;
    render(&inv, &key).await;
    let screen_id = player.open_gui(gui).await;
    let id = player.get_id();
    let first = STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.sessions.insert(
            (id.high, id.low, screen_id),
            Session {
                key: key.clone(),
                inv: Rc::new(inv),
            },
        );
        viewers_of(&st, &key) == 1
    });
    if first {
        set_lid(&player.get_world(), &key, true).await;
    }
    player.get_inventory().sync();
}

async fn render(inv: &Inventory, key: &PosKey) {
    let (tier, page, slots) = STATE.with(|s| {
        s.borrow()
            .chests
            .get(key)
            .map_or((Tier::Iron, 0, Vec::new()), |c| {
                (c.tier, c.page, c.slots.clone())
            })
    });
    if tier.paged() {
        let (start, end) = page_range(tier, page);
        for i in 0..PAGE_SLOTS {
            let src = start + i;
            let stack = if src < end {
                slots.get(src).and_then(Clone::clone)
            } else {
                None
            };
            set_gui_slot(inv, i as u32, stack).await;
        }
        let paper = ItemStack::new("minecraft:paper", 1);
        let _ = paper
            .set_typed_component(
                DataComponent::ItemName,
                TypedComponent::StringValue(format!("Page {}/{}", page + 1, tier.page_count())),
            )
            .await;
        inv.set_item(PAGE_CONTROL_SLOT as u32, Some(paper)).await;
    } else {
        for i in 0..tier.slots() {
            set_gui_slot(inv, i as u32, slots.get(i).and_then(Clone::clone)).await;
        }
    }
}

async fn set_gui_slot(inv: &Inventory, slot: u32, stack: Option<Stack>) {
    match stack {
        Some(s) if s.count > 0 && !s.item.is_empty() => {
            inv.set_item(slot, Some(ItemStack::new(&s.item, s.count)))
                .await;
        }
        _ => inv.set_item(slot, None).await,
    }
}

fn restore_saved(world: &World, pos: BlockPos, key: &PosKey) {
    let needs = STATE.with(|s| s.borrow().chests.get(key).is_some_and(|c| !c.restored));
    if !needs {
        return;
    }
    let saved = world
        .get_block_entity_nbt(pos)
        .and_then(|b| nbt::read_string_field(&b, NBT_FIELD))
        .and_then(|t| serde_json::from_str::<Saved>(&t).ok());
    STATE.with(|s| {
        if let Some(c) = s.borrow_mut().chests.get_mut(key) {
            let (restored, tier, slots) =
                chest::restore_slots(c.restored, c.tier, std::mem::take(&mut c.slots), saved);
            c.restored = restored;
            c.tier = tier;
            c.slots = slots;
            c.saved = Some(Saved {
                tier: c.tier.path().to_string(),
                slots: c.slots.clone(),
            });
            c.dirty = false;
        }
    });
}

async fn non_empty(item: Option<ItemStack>) -> Option<ItemStack> {
    let item = item?;
    if item.get_count().await == 0 || stack::normalize(&item.get_registry_key().await).is_empty() {
        None
    } else {
        Some(item)
    }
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
        let Some(tier) = STATE.with(|s| s.borrow().chests.get(&key).map(|c| c.tier)) else {
            return;
        };
        let top = top_slots(tier) as i16;
        let in_top = ev.slot >= 0 && ev.slot < top;
        let shift = matches!(ev.click_type, ClickType::ShiftLeft | ClickType::ShiftRight);
        if !in_top {
            if matches!(ev.click_type, ClickType::DoubleClick) {
                let _ = event.update(|e| e.cancelled = true);
                return;
            }
            if !shift || ev.slot < 0 {
                return;
            }
        }
        let _ = event.update(|e| e.cancelled = true);
        if in_top {
            click_top(
                &ev.player,
                &key,
                tier,
                ev.slot as usize,
                ev.click_type,
                non_empty(ev.cursor).await,
            )
            .await;
        } else if let Some(item) = non_empty(ev.clicked_item).await {
            shift_in(&ev.player, &key, ev.slot as u32 - top as u32, item).await;
        }
        refresh_session(&ev.player, skey, &key).await;
        ev.player.get_inventory().sync();
    }
}

async fn click_top(
    player: &Player,
    key: &PosKey,
    tier: Tier,
    slot: usize,
    click: ClickType,
    cursor: Option<ItemStack>,
) {
    if tier.paged() && slot == PAGE_CONTROL_SLOT {
        STATE.with(|s| {
            if let Some(c) = s.borrow_mut().chests.get_mut(key) {
                let n = c.tier.page_count();
                c.page = (c.page + 1) % n.max(1);
            }
        });
        return;
    }
    let idx = chest_index(key, tier, slot);
    let Some(idx) = idx else { return };
    let inv = player.get_inventory();
    match click {
        ClickType::ShiftLeft | ClickType::ShiftRight => {
            let took = STATE.with(|s| {
                s.borrow_mut().chests.get_mut(key).and_then(|c| {
                    let got = c.slots.get_mut(idx).and_then(Option::take);
                    if got.is_some() {
                        c.dirty = true;
                    }
                    got
                })
            });
            if let Some(st) = took {
                let left = inv
                    .give_item(ItemStack::new(&st.item, st.count), false)
                    .await;
                if let Some(rest) = left {
                    let n = rest.get_count().await;
                    STATE.with(|s| {
                        if let Some(c) = s.borrow_mut().chests.get_mut(key) {
                            c.slots[idx] = Some(Stack::new(&st.item, n));
                            c.dirty = true;
                        }
                    });
                }
            }
        }
        ClickType::Left | ClickType::Right => match cursor {
            None => {
                let took = STATE.with(|s| {
                    let mut stt = s.borrow_mut();
                    let c = stt.chests.get_mut(key)?;
                    let cell = c.slots.get_mut(idx)?;
                    let Some(have) = cell else { return None };
                    let take = if matches!(click, ClickType::Right) {
                        have.count.div_ceil(2)
                    } else {
                        have.count
                    };
                    let n = take.min(have.count);
                    have.count -= n;
                    let item = have.item.clone();
                    if have.count == 0 {
                        *cell = None;
                    }
                    c.dirty = true;
                    Some(Stack::new(item, n))
                });
                if let Some(st) = took {
                    inv.set_cursor_item(Some(ItemStack::new(&st.item, st.count)))
                        .await;
                }
            }
            Some(held) => {
                let name = stack::normalize(&held.get_registry_key().await);
                if name.is_empty() {
                    return;
                }
                let have = held.get_count().await;
                let right = matches!(click, ClickType::Right);
                let amount = if right { 1 } else { have };
                enum Put {
                    None,
                    Count(u8),
                    Swap(Stack),
                }
                let put = STATE.with(|s| {
                    let mut stt = s.borrow_mut();
                    let Some(c) = stt.chests.get_mut(key) else {
                        return Put::None;
                    };
                    match c.slots.get_mut(idx) {
                        Some(cell @ None) => {
                            let n = amount.min(stack::stack_limit(&name));
                            *cell = Some(Stack::new(&name, n));
                            c.dirty = true;
                            Put::Count(n)
                        }
                        Some(Some(have_s)) if have_s.item == name => {
                            let room = stack::stack_limit(&name) - have_s.count;
                            let n = amount.min(room);
                            have_s.count += n;
                            if n > 0 {
                                c.dirty = true;
                            }
                            Put::Count(n)
                        }
                        Some(Some(have_s)) if !right => {
                            let old = have_s.clone();
                            *have_s = Stack::new(&name, have);
                            c.dirty = true;
                            Put::Swap(old)
                        }
                        _ => Put::None,
                    }
                });
                match put {
                    Put::Count(n) if n > 0 => {
                        let rest = have - n;
                        if rest == 0 {
                            inv.set_cursor_item(None).await;
                        } else {
                            held.set_count(rest).await;
                            inv.set_cursor_item(Some(held)).await;
                        }
                    }
                    Put::Swap(old) => {
                        inv.set_cursor_item(Some(ItemStack::new(&old.item, old.count)))
                            .await;
                    }
                    _ => {}
                }
            }
        },
        _ => {}
    }
}

fn chest_index(key: &PosKey, tier: Tier, slot: usize) -> Option<usize> {
    if tier.paged() {
        if slot >= PAGE_SLOTS {
            return None;
        }
        let page = STATE.with(|s| s.borrow().chests.get(key).map_or(0, |c| c.page));
        let (start, end) = page_range(tier, page);
        let i = start + slot;
        (i < end).then_some(i)
    } else {
        (slot < tier.slots()).then_some(slot)
    }
}

async fn shift_in(player: &Player, key: &PosKey, rel: u32, item: ItemStack) {
    let inv = player.get_inventory();
    let storage_index = if rel < 27 { rel + 9 } else { rel - 27 };
    let name = stack::normalize(&item.get_registry_key().await);
    let have = item.get_count().await;
    let put = STATE.with(|s| {
        s.borrow_mut().chests.get_mut(key).map_or(0, |c| {
            let put = have.saturating_sub(stack::insert(&mut c.slots, &Stack::new(&name, have)));
            if put > 0 {
                c.dirty = true;
            }
            put
        })
    });
    if put == 0 {
        return;
    }
    let mut contents = inv.get_storage_contents();
    let Some(cell) = usize::try_from(storage_index)
        .ok()
        .and_then(|i| contents.get_mut(i))
    else {
        return;
    };
    if put >= have {
        *cell = None;
    } else {
        item.set_count(have - put).await;
        *cell = Some(item);
    }
    inv.set_storage_contents(contents).await;
}

async fn refresh_session(player: &Player, skey: (u64, u64, u8), key: &PosKey) {
    // Clone the Rc, keep the session. Taking it out across `render` lets a
    // chest tick see 0 viewers and close the lid (flicker on shift-click).
    let inv = STATE.with(|s| {
        s.borrow()
            .sessions
            .get(&skey)
            .map(|sess| Rc::clone(&sess.inv))
    });
    if let Some(inv) = inv {
        render(&inv, key).await;
    }
    let _ = player;
}

struct OnClose;
impl EventHandler<InventoryCloseEvent> for OnClose {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = ev.player.get_id();
        let key = STATE.with(|s| {
            s.borrow_mut()
                .sessions
                .remove(&(id.high, id.low, ev.screen_id))
                .map(|sess| sess.key)
        });
        if let Some(key) = key {
            sync_lid(&ev.player.get_world(), &key).await;
        }
    }
}

struct OnLeave;
impl EventHandler<PlayerLeaveEvent> for OnLeave {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = ev.player.get_id();
        let keys = STATE.with(|s| {
            let mut st = s.borrow_mut();
            let keys: Vec<PosKey> = st
                .sessions
                .iter()
                .filter(|(k, _)| k.0 == id.high && k.1 == id.low)
                .map(|(_, sess)| sess.key.clone())
                .collect();
            st.sessions.retain(|k, _| k.0 != id.high || k.1 != id.low);
            keys
        });
        let world = ev.player.get_world();
        for key in keys {
            sync_lid(&world, &key).await;
        }
    }
}

struct OnTick;
impl EventHandler<PluginBlockEntityTickEvent> for OnTick {
    async fn handle(&self, _server: Server, event: EventRef<'_, PluginBlockEntityTickEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(tier) = Tier::parse(&ev.type_name) else {
            return;
        };
        let pos = ev.position;
        if tier_at(&ev.target_world, pos).is_none() {
            return;
        }
        let key = key_of(&ev.target_world, pos);
        track(&ev.target_world, pos, tier);
        restore_saved(&ev.target_world, pos, &key);
        if is_open(&ev.target_world, pos) != STATE.with(|s| lid_open(viewers_of(&s.borrow(), &key)))
        {
            sync_lid(&ev.target_world, &key).await;
        }
        let to_save = STATE.with(|s| {
            let mut st = s.borrow_mut();
            let c = st.chests.get_mut(&key)?;
            c.since_save += 1;
            if c.since_save < 40 {
                return None;
            }
            c.since_save = 0;
            if !c.dirty {
                return None;
            }
            let snap = Saved {
                tier: c.tier.path().to_string(),
                slots: c.slots.clone(),
            };
            c.saved = Some(snap.clone());
            c.dirty = false;
            Some(snap)
        });
        if let Some(sv) = to_save {
            let json = serde_json::to_string(&sv).unwrap_or_else(|_| "{}".into());
            let bytes = nbt::write_be(tier.block_id(), NBT_FIELD, &json);
            let _ = ev.target_world.set_block_entity_nbt(pos, &bytes);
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
        id.high ^= 0x4952_4F4E_4348_5354;
        java.send_resource_pack(pumpkin_plugin_api::player::JavaResourcePack {
            id,
            url,
            hash: sha1,
            forced: false,
            prompt_message: Some(TextComponent::text("Iron Chests textures")),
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
        for t in Tier::ALL {
            let _ = inv
                .give_item(named_stack(t.block_id(), 1).await, true)
                .await;
        }
        for u in UPGRADES {
            let _ = inv.give_item(named_stack(u.id, 1).await, true).await;
        }
        sender.send_message(TextComponent::text(
            "Iron Chests kit: six chests and eight upgrades.",
        ));
        Ok(1)
    }
}

async fn named_stack(name: &str, count: u8) -> ItemStack {
    let stack = ItemStack::new(name, count.max(1));
    let _ = stack
        .set_typed_component(
            DataComponent::ItemModel,
            TypedComponent::StringValue(name.to_string()),
        )
        .await;
    stack
}

pumpkin_plugin_api::register_plugin!(IronChestsPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chests_do_not_occlude_and_append_open() {
        let d = definition(Tier::Iron);
        assert!(!d.can_occlude, "inset chest must not cull neighbour faces");
        assert_eq!(d.properties[0].name, "facing");
        assert_eq!(d.properties[1].name, OPEN_PROP);
        assert_eq!(d.default_state[1].name, OPEN_PROP);
        assert_eq!(d.default_state[1].value, "false");
        assert!(matches!(d.collision_shape, BlockShape::FullCube));
        assert!(!definition(Tier::Crystal).can_occlude);
    }

    #[test]
    fn new_chest_is_unrestored() {
        let c = Chest::new(Tier::Iron);
        assert!(!c.restored, "first sight after load must read NBT");
        assert!(c.slots.iter().all(Option::is_none));
    }

    #[test]
    fn ipc_peek_unknown_is_absent() {
        let at = InvAt {
            world: "w".into(),
            x: 0,
            y: 0,
            z: 0,
        };
        let req = tech_common::ipc::encode_request("ironchests.inv.peek", &at).unwrap();
        let resp = handle_inv_ipc(&req).unwrap();
        let peek: InvPeek = tech_common::ipc::decode_ok(&resp).unwrap();
        assert!(!peek.present);
    }
}

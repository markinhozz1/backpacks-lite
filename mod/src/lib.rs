//! Camada WASM do Backpacks Lite para o Horizon `f1bb66f`.
//!
//! - Clique direito segurando qualquer mochila (`ItemPart::use_item`) ou em uma
//!   mochila colocada no chão (`BlockPart::use_without_item` / `use_item_on`)
//!   abre o inventário real via `MenusServerHost::open_menu` (27, 36, 54 slots
//!   e múltiplas páginas para Ouro 81, Diamante 108 e Netherita 120).
//! - Os itens são salvos em `menu_clicked` e `menu_closed`, aplicando upgrades
//!   de Compactação (`Compacting`), Void e Alimentação automática (`Feeding`).
//! - Segurar um item de upgrade e clicar com o botão direito numa mochila no chão
//!   instala o upgrade diretamente nela.

use backpacks_lite_core::{compacting_rules, BackpackTier, Upgrade, UpgradeKind};
use mod_api::{
    BlockEntityPart, BlockEntityTickReply, BlockPart, BlocksEvent, Command, CommandArgumentValue,
    Compound, Flow, Hooks, HostSide, InteractionResult, ItemPart, ItemStack, ItemsEvent,
    MenuClickedEvent, MenuClosedEvent, MenuReplace, RegisterCommandsEvent, Registrar,
    RegistrationContext, RenderShape, RunModCommandEvent, ServerHost, ServerTickEvent,
    ServerTickPhase, Tag, Text, UseItemEvent, UseItemOnEvent, UseWithoutItemEvent,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Default)]
struct Mod;

struct BackpackBlock;
struct BackpackItem;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum PackKey {
    Player(u128, BackpackTier),
    Placed(String, [i32; 3]),
}

#[derive(Clone, Debug)]
struct LivePack {
    tier: BackpackTier,
    slots: Vec<Option<ItemStack>>,
    upgrades: Vec<Upgrade>,
    page: usize,
}

impl LivePack {
    fn new(tier: BackpackTier) -> Self {
        Self {
            tier,
            slots: vec![None; tier.inventory_slots()],
            upgrades: Vec::new(),
            page: 0,
        }
    }

    fn total_pages(&self) -> usize {
        self.slots.len().div_ceil(54).max(1)
    }

    fn page_bounds(&self) -> (usize, usize, u8) {
        let total_pages = self.total_pages();
        let page = self.page.min(total_pages - 1);
        let start = page * 54;
        let count = (self.slots.len().saturating_sub(start)).min(54);
        let rows = (count.div_ceil(9)).clamp(1, 6) as u8;
        (start, count, rows)
    }

    fn has_upgrade(&self, kind: UpgradeKind) -> bool {
        self.upgrades.iter().any(|u| u.enabled && u.kind == kind)
    }

    fn install_upgrade(&mut self, kind: UpgradeKind) -> Result<(), String> {
        if self.upgrades.len() >= self.tier.upgrade_slots() {
            return Err(format!(
                "sem slot de upgrade ({}/{} usados)",
                self.upgrades.len(),
                self.tier.upgrade_slots()
            ));
        }
        self.upgrades.push(Upgrade::new(kind));
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct OpenSession {
    key: PackKey,
    start_slot: usize,
    slot_count: usize,
}

#[derive(Default)]
struct PackManager {
    packs: BTreeMap<PackKey, LivePack>,
    open_windows: BTreeMap<(u128, i32), OpenSession>,
}

static TICKS: AtomicU64 = AtomicU64::new(0);
static MANAGER: Mutex<Option<PackManager>> = Mutex::new(None);

fn with_manager<R>(f: impl FnOnce(&mut PackManager) -> R) -> R {
    let mut guard = MANAGER.lock().unwrap_or_else(|poison| poison.into_inner());
    let mgr = guard.get_or_insert_with(PackManager::default);
    f(mgr)
}

fn tier_template(tier: BackpackTier) -> &'static str {
    match tier {
        BackpackTier::Leather => "minecraft:oak_planks",
        BackpackTier::Copper => "minecraft:copper_block",
        BackpackTier::Iron => "minecraft:iron_block",
        BackpackTier::Gold => "minecraft:gold_block",
        BackpackTier::Diamond => "minecraft:diamond_block",
        BackpackTier::Netherite => "minecraft:netherite_block",
    }
}

fn tier_label(tier: BackpackTier) -> &'static str {
    match tier {
        BackpackTier::Leather => "Mochila",
        BackpackTier::Copper => "Mochila de Cobre",
        BackpackTier::Iron => "Mochila de Ferro",
        BackpackTier::Gold => "Mochila de Ouro",
        BackpackTier::Diamond => "Mochila de Diamante",
        BackpackTier::Netherite => "Mochila de Netherita",
    }
}

fn open_pack_for_player(
    host: &mut dyn ServerHost,
    uuid: u128,
    key: PackKey,
    tier: BackpackTier,
) -> bool {
    let (rows, title, page_items, start_slot, slot_count) = with_manager(|mgr| {
        let pack = mgr.packs.entry(key.clone()).or_insert_with(|| LivePack::new(tier));
        let (start, count, rows) = pack.page_bounds();
        let total_pages = pack.total_pages();
        let title = if total_pages > 1 {
            format!(
                "{} (Pag {}/{})",
                tier_label(pack.tier),
                pack.page.min(total_pages - 1) + 1,
                total_pages
            )
        } else {
            tier_label(pack.tier).to_string()
        };
        let mut items = Vec::with_capacity((rows as usize) * 9);
        for i in 0..count {
            items.push(pack.slots.get(start + i).cloned().flatten());
        }
        (rows, title, items, start, count)
    });

    if let Ok(Some(window)) = host.open_menu(
        uuid,
        rows,
        Text::literal(title),
        page_items,
        MenuReplace::CloseFirst,
    ) {
        with_manager(|mgr| {
            mgr.open_windows.insert(
                (uuid, window),
                OpenSession {
                    key,
                    start_slot,
                    slot_count,
                },
            );
        });
        return true;
    }
    false
}

fn sync_window_slots(host: &mut dyn ServerHost, uuid: u128, window: i32, closing: bool) {
    let session = with_manager(|mgr| {
        if closing {
            mgr.open_windows.remove(&(uuid, window))
        } else {
            mgr.open_windows.get(&(uuid, window)).cloned()
        }
    });
    let Some(session) = session else {
        return;
    };
    let Some(menu) = host.menu(uuid, window) else {
        return;
    };

    let mut read_slots = Vec::with_capacity(session.slot_count);
    for i in 0..session.slot_count {
        read_slots.push(menu.slot(host, i).flatten());
    }

    let mut run_compact = false;
    let mut run_void = false;
    with_manager(|mgr| {
        if let Some(pack) = mgr.packs.get_mut(&session.key) {
            for (i, item) in read_slots.into_iter().enumerate() {
                if let Some(dst) = pack.slots.get_mut(session.start_slot + i) {
                    *dst = item;
                }
            }
            if closing {
                run_compact = pack.has_upgrade(UpgradeKind::Compacting);
                run_void = pack.has_upgrade(UpgradeKind::Void);
            }
        }
    });

    if closing && run_void {
        apply_void_upgrade(host, &session.key);
    }
    if closing && run_compact {
        apply_compacting_upgrade(host, &session.key);
    }
}

fn apply_void_upgrade(host: &dyn ServerHost, key: &PackKey) {
    let void_targets = ["minecraft:cobblestone", "minecraft:dirt", "minecraft:gravel"];
    with_manager(|mgr| {
        let Some(pack) = mgr.packs.get_mut(key) else {
            return;
        };
        for slot in &mut pack.slots {
            if let Some(stack) = slot {
                let id = stack.item().id(host);
                if void_targets.contains(&id.as_str()) {
                    *slot = None;
                }
            }
        }
    });
}

fn apply_compacting_upgrade(host: &dyn ServerHost, key: &PackKey) {
    let mut item_keys_by_id = BTreeMap::new();
    for k in host.item_keys() {
        item_keys_by_id.insert(k.id(host), k);
    }

    with_manager(|mgr| {
        let Some(pack) = mgr.packs.get_mut(key) else {
            return;
        };
        for rule in compacting_rules() {
            let Some(&out_key) = item_keys_by_id.get(rule.output) else {
                continue;
            };
            let total: u32 = pack
                .slots
                .iter()
                .filter_map(|s| s.as_ref())
                .filter(|s| s.item().id(host) == rule.input)
                .map(ItemStack::count)
                .sum();
            let made = total / rule.input_count;
            if made == 0 {
                continue;
            }
            let mut to_consume = made * rule.input_count;
            for slot in &mut pack.slots {
                if to_consume == 0 {
                    break;
                }
                if let Some(stack) = slot {
                    if stack.item().id(host) == rule.input {
                        let c = stack.count();
                        let take = to_consume.min(c);
                        to_consume -= take;
                        if c == take {
                            *slot = None;
                        } else {
                            let _ = stack.set_count(c - take);
                        }
                    }
                }
            }
            // Insere os blocos compactados
            let mut left = made;
            for slot in &mut pack.slots {
                if left == 0 {
                    break;
                }
                if let Some(stack) = slot {
                    if stack.item() == out_key && stack.count() < 64 {
                        let add = left.min(64 - stack.count());
                        let _ = stack.set_count(stack.count() + add);
                        left -= add;
                    }
                }
            }
            for slot in &mut pack.slots {
                if left == 0 {
                    break;
                }
                if slot.is_none() {
                    let add = left.min(64);
                    *slot = ItemStack::new(out_key, add);
                    left -= add;
                }
            }
        }
    });
}

fn tick_feeding_upgrades(host: &mut dyn ServerHost) {
    let foods = [
        ("minecraft:cooked_beef", 8, 12.8f32),
        ("minecraft:cooked_porkchop", 8, 12.8f32),
        ("minecraft:golden_carrot", 6, 14.4f32),
        ("minecraft:bread", 5, 6.0f32),
        ("minecraft:cooked_chicken", 6, 7.2f32),
        ("minecraft:baked_potato", 5, 6.0f32),
        ("minecraft:apple", 4, 2.4f32),
    ];

    let players = host.players().server_players();
    for player in players {
        let Some(food) = player.food(host) else {
            continue;
        };
        if food.level >= 18 {
            continue;
        }
        let uuid = player.uuid();
        let consumed: Option<(i32, f32)> = with_manager(|mgr| {
            for (key, pack) in &mut mgr.packs {
                if !matches!(key, PackKey::Player(u, _) if *u == uuid) {
                    continue;
                }
                if !pack.has_upgrade(UpgradeKind::Feeding) {
                    continue;
                }
                for slot in &mut pack.slots {
                    if let Some(stack) = slot {
                        let id = stack.item().id(host);
                        if let Some(&(_, restore, sat)) = foods.iter().find(|f| f.0 == id) {
                            let c = stack.count();
                            if c <= 1 {
                                *slot = None;
                            } else {
                                let _ = stack.set_count(c - 1);
                            }
                            return Some((restore, sat));
                        }
                    }
                }
            }
            None
        });
        if let Some((restore, sat)) = consumed {
            let _ = player.feed(host, restore, sat);
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        for tier in BackpackTier::ALL {
            let mut block = mod_api::Block::new(tier.block_id(), tier_template(tier));
            block.properties.hardness = Some(1.0);
            block.properties.render_shape = Some(RenderShape::Model);
            block.properties.occludes = Some(false);
            event.blocks.push(block);
        }
    }

    fn items(&self, _: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        for (id, template) in [
            ("upgrade_base", "minecraft:leather"),
            ("pickup_upgrade", "minecraft:hopper"),
            ("filter_upgrade", "minecraft:paper"),
            ("magnet_upgrade", "minecraft:iron_ingot"),
            ("feeding_upgrade", "minecraft:apple"),
            ("compacting_upgrade", "minecraft:piston"),
            ("void_upgrade", "minecraft:obsidian"),
            ("stack_upgrade_tier_1", "minecraft:copper_ingot"),
            ("stack_upgrade_tier_2", "minecraft:iron_ingot"),
            ("stack_upgrade_tier_3", "minecraft:gold_ingot"),
            ("stack_upgrade_tier_4", "minecraft:diamond"),
        ] {
            event.items.push(mod_api::Item::new(id, template));
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let kind = registrar
            .block_entity_type("backpack")
            .blocks(&[
                "backpack",
                "copper_backpack",
                "iron_backpack",
                "gold_backpack",
                "diamond_backpack",
                "netherite_backpack",
            ])
            .build();
        registrar
            .block_entity_part(&kind, BackpackBlock)
            .expect("block entity da mochila");

        for tier in BackpackTier::ALL {
            let item_key = registrar.item_key(&format!("backpacks_lite:{}", tier.block_id()));
            registrar.item_part(item_key, BackpackItem);
        }
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        sync_window_slots(host, event.uuid, event.window, false);
    }

    fn menu_closed(&self, host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        sync_window_slots(host, event.uuid, event.window, true);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let ticks = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if ticks % 40 == 0 {
            tick_feeding_upgrades(host);
        }
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("bp open"));
        event.commands.push(Command::new("bp info"));
        event.commands.push(Command::new("bp page <num:integer>"));
        event.commands.push(Command::new("bp tier <tier:word>"));
        event.commands.push(Command::new("bp upgrade <name:word>"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let path = event.command.literals.as_slice();
        if path.first().map(String::as_str) != Some("bp") {
            return Flow::Continue;
        }
        let Some(player) = host.players().acting_player() else {
            let _ = host
                .commands()
                .feedback(Text::literal("Backpacks Lite: use este comando como jogador."));
            return Flow::Cancel;
        };
        let uuid = player.uuid();
        let sub = path.get(1).map(String::as_str).unwrap_or("");

        let held_tier = BackpackTier::Leather;
        let key = PackKey::Player(uuid, held_tier);

        match sub {
            "open" => {
                open_pack_for_player(host, uuid, key, held_tier);
                Flow::Cancel
            }
            "page" => {
                let Some(CommandArgumentValue::Integer(num)) = event.command.argument("num") else {
                    return Flow::Continue;
                };
                let page_idx = (*num).max(1) as usize - 1;
                with_manager(|mgr| {
                    let pack = mgr
                        .packs
                        .entry(key.clone())
                        .or_insert_with(|| LivePack::new(held_tier));
                    let total = pack.total_pages();
                    pack.page = page_idx.min(total - 1);
                });
                open_pack_for_player(host, uuid, key, held_tier);
                Flow::Cancel
            }
            "info" => {
                let msg = with_manager(|mgr| {
                    let pack = mgr
                        .packs
                        .entry(key.clone())
                        .or_insert_with(|| LivePack::new(held_tier));
                    let used = pack.slots.iter().filter(|s| s.is_some()).count();
                    format!(
                        "{}: {}/{} slots usados | pag {}/{} | {}/{} upgrades",
                        tier_label(pack.tier),
                        used,
                        pack.slots.len(),
                        pack.page + 1,
                        pack.total_pages(),
                        pack.upgrades.len(),
                        pack.tier.upgrade_slots()
                    )
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            "tier" => {
                let Some(CommandArgumentValue::String(name)) = event.command.argument("tier")
                else {
                    return Flow::Continue;
                };
                let Some(tier) = BackpackTier::parse(name) else {
                    let _ = host
                        .commands()
                        .feedback(Text::literal(format!("Backpacks Lite: tier inválido '{name}'.")));
                    return Flow::Cancel;
                };
                open_pack_for_player(host, uuid, PackKey::Player(uuid, tier), tier);
                Flow::Cancel
            }
            "upgrade" => {
                let Some(CommandArgumentValue::String(name)) = event.command.argument("name")
                else {
                    return Flow::Continue;
                };
                let Some(kind) = UpgradeKind::parse(name) else {
                    let _ = host
                        .commands()
                        .feedback(Text::literal(format!("Backpacks Lite: upgrade inválido '{name}'.")));
                    return Flow::Cancel;
                };
                let msg = with_manager(|mgr| {
                    let pack = mgr
                        .packs
                        .entry(key.clone())
                        .or_insert_with(|| LivePack::new(held_tier));
                    match pack.install_upgrade(kind) {
                        Ok(()) => format!("Mochila: upgrade {:?} instalado!", kind),
                        Err(err) => format!("Mochila: {err}"),
                    }
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            _ => Flow::Continue,
        }
    }
}

#[mod_api::horizon_part]
impl ItemPart for BackpackItem {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(server) = host else {
            return Some(InteractionResult::Success);
        };
        let id = event.stack.item().id(server);
        let tier = BackpackTier::parse(&id)?;
        let key = PackKey::Player(event.player, tier);
        if open_pack_for_player(server, event.player, key, tier) {
            Some(InteractionResult::Success)
        } else {
            None
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for BackpackBlock {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        interact_placed_backpack(host, event.click.pos, None)
    }

    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let held_id = event.click.stack.map(|s| s.item().id(host));
        interact_placed_backpack(host, event.click.pos, held_id)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for BackpackBlock {
    fn block_entity_ticks(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::BlockEntityTicksEvent<'_>,
    ) {
        event.ticks = false;
    }

    fn block_entity_tick(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::BlockEntityTickEvent<'_>,
    ) {
        *event.reply = BlockEntityTickReply::Unchanged;
    }
}

fn interact_placed_backpack(
    host: &mut dyn ServerHost,
    pos: [i32; 3],
    held_item: Option<String>,
) -> Option<InteractionResult> {
    let level = host.level(host.dimension())?;
    let id = level.block(host, pos)?.id(host);
    let tier = BackpackTier::parse(&id)?;
    let dim = level
        .dimension()
        .id(host)
        .unwrap_or_else(|| "minecraft:overworld".to_string());
    let key = PackKey::Placed(dim, pos);

    // Atualiza NBT do bloco
    if let Some(entity) = host.block_entity(level, pos) {
        let mut data = Compound::new();
        data.insert("Tier".into(), Tag::String(tier.block_id().into()));
        data.insert("Slots".into(), Tag::Int(tier.inventory_slots() as i32));
        data.insert("UpgradeSlots".into(), Tag::Int(tier.upgrade_slots() as i32));
        let _ = entity.merge_data(host, data);
        host.block_entity_sync(pos);
    }

    let player = host.players().acting_player()?;
    let uuid = player.uuid();

    // Se estiver segurando um item de upgrade, instala na mochila colocada!
    if let Some(held) = held_item {
        if let Some(kind) = UpgradeKind::parse(&held) {
            let msg = with_manager(|mgr| {
                let pack = mgr.packs.entry(key.clone()).or_insert_with(|| LivePack::new(tier));
                match pack.install_upgrade(kind) {
                    Ok(()) => format!("Mochila: upgrade {:?} instalado!", kind),
                    Err(err) => format!("Mochila: {err}"),
                }
            });
            let _ = player.tell(host, Text::literal(msg));
            return Some(InteractionResult::Success);
        }
    }

    if open_pack_for_player(host, uuid, key, tier) {
        Some(InteractionResult::Success)
    } else {
        None
    }
}

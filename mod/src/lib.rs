//! Camada WASM do Backpacks Lite para o Horizon `f1bb66f`.
//!
//! As regras ficam em `backpacks-lite-core`. Aqui registramos os 6 tiers de
//! mochila, os upgrades, o block entity `backpacks_lite:backpack` e os
//! comandos `/bp ...`.

use backpacks_lite_core::{Backpack, BackpackTier, Upgrade, UpgradeKind};
use mod_api::{
    BlockEntityPart, BlockEntityTickReply, BlockPart, BlocksEvent, Command, CommandArgumentValue,
    Compound, Flow, Hooks, InteractionResult, ItemsEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RenderShape, RunModCommandEvent, ServerHost, ServerTickEvent,
    ServerTickPhase, Tag, Text, UseItemOnEvent, UseWithoutItemEvent,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Default)]
struct Mod;

struct BackpackBlock;

static TICKS: AtomicU64 = AtomicU64::new(0);
static PLAYER_PACKS: Mutex<BTreeMap<u128, Backpack>> = Mutex::new(BTreeMap::new());

fn with_player_pack<R>(uuid: u128, f: impl FnOnce(&mut Backpack) -> R) -> R {
    let mut guard = PLAYER_PACKS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let pack = guard
        .entry(uuid)
        .or_insert_with(|| Backpack::new(BackpackTier::Leather));
    f(pack)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        for tier in BackpackTier::ALL {
            let mut block = mod_api::Block::new(tier.block_id(), "minecraft:chest");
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
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("bp info"));
        event.commands.push(Command::new("bp tier <tier:word>"));
        event.commands.push(Command::new("bp put <item:word> <count:integer>"));
        event.commands.push(Command::new("bp take <slot:integer> <count:integer>"));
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

        match sub {
            "info" => {
                let msg = with_player_pack(uuid, |bp| {
                    format!(
                        "Mochila {:?}: {}/{} slots usados | pilha máx {} ({}x) | {}/{} upgrades",
                        bp.tier,
                        bp.used_slots(),
                        bp.slots.len(),
                        bp.max_stack_size(),
                        bp.stack_multiplier(),
                        bp.upgrades.len(),
                        bp.tier.upgrade_slots()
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
                let msg = with_player_pack(uuid, |bp| {
                    *bp = Backpack::new(tier);
                    format!(
                        "Backpacks Lite: mochila trocada para {:?} ({} slots, {} upgrades).",
                        tier,
                        tier.inventory_slots(),
                        tier.upgrade_slots()
                    )
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            "put" => {
                let Some(CommandArgumentValue::String(item)) = event.command.argument("item")
                else {
                    return Flow::Continue;
                };
                let Some(CommandArgumentValue::Integer(count)) = event.command.argument("count")
                else {
                    return Flow::Continue;
                };
                let count = (*count).max(0) as u32;
                let msg = with_player_pack(uuid, |bp| {
                    let out = bp.insert_item(item, count);
                    format!(
                        "Mochila: inseridos {}x {} (void={}, restante={})",
                        out.inserted, item, out.voided, out.remaining
                    )
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            "take" => {
                let Some(CommandArgumentValue::Integer(slot)) = event.command.argument("slot")
                else {
                    return Flow::Continue;
                };
                let Some(CommandArgumentValue::Integer(count)) = event.command.argument("count")
                else {
                    return Flow::Continue;
                };
                let slot = (*slot).max(0) as usize;
                let count = (*count).max(0) as u32;
                let msg = with_player_pack(uuid, |bp| match bp.take_from_slot(slot, count) {
                    Ok(stack) => format!("Mochila: retirados {}x {} do slot {}", stack.count, stack.id, slot),
                    Err(err) => format!("Mochila: {err}"),
                });
                let _ = host.commands().feedback(Text::literal(msg));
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
                let msg = with_player_pack(uuid, |bp| match bp.install_upgrade(Upgrade::new(kind)) {
                    Ok(()) => format!("Mochila: upgrade {:?} instalado.", kind),
                    Err(err) => format!("Mochila: {err}"),
                });
                let _ = host.commands().feedback(Text::literal(msg));
                Flow::Cancel
            }
            _ => Flow::Continue,
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let ticks = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if ticks % 200 == 0 {
            let _ = host
                .messages()
                .broadcast(Text::literal(format!("backpacks_lite: {ticks} server ticks")));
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
        inspect_placed_backpack(host, event.click.pos)
    }

    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        inspect_placed_backpack(host, event.click.pos)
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

fn inspect_placed_backpack(
    host: &mut dyn ServerHost,
    pos: [i32; 3],
) -> Option<InteractionResult> {
    let level = host.level(host.dimension())?;
    let id = level.block(host, pos)?.id(host);
    let tier = BackpackTier::parse(&id)?;
    let entity = host.block_entity(level, pos)?;
    let mut data = Compound::new();
    data.insert("Tier".into(), Tag::String(tier.block_id().into()));
    data.insert("Slots".into(), Tag::Int(tier.inventory_slots() as i32));
    data.insert("UpgradeSlots".into(), Tag::Int(tier.upgrade_slots() as i32));
    let _ = entity.merge_data(host, data);
    host.block_entity_sync(pos);
    Some(InteractionResult::Success)
}

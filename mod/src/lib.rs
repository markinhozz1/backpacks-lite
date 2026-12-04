//! Camada WASM do Backpacks Lite para o Horizon `f1bb66f`.
//!
//! - Cada um dos 6 tiers de mochila registra:
//!   - `block_container` com `slots` reais (27, 36, 54, 81, 108, 120) e menu próprio
//!     (`backpacks_lite:<tier>`);
//!   - `item_container` com a mesma quantidade de slots dentro do `minecraft:container`
//!     do item (armazenamento real na própria mochila!);
//!   - `BlockEntityPart::screen` com layout largo em **tela única** (sem paginação):
//!     Couro 9x3 (27), Cobre 9x4 (36), Ferro 9x6 (54), Ouro 14x6 (81),
//!     Diamante 18x6 (108) e Netherita 20x6 (120).
//! - Clique direito com a mochila na mão (`ItemPart::use_item`) abre o menu com
//!   `player.open_mod_menu` + `player.back_mod_menu_slots(MenuSlotPlace::HeldItem)`
//!   para arrastar, colocar, tirar e dar shift-click em itens reais.
//! - Clique direito na mochila colocada no chão abre o container nativo do bloco
//!   (ou instala um upgrade se estiver segurando um item de upgrade).

use backpacks_lite_core::{BackpackTier, UpgradeKind};
use mod_api::{
    BlockEntityPart, BlockEntityTickReply, BlockPart, BlocksEvent, Command, CommandArgumentValue,
    Flow, Hooks, Host, HostSide, InteractionResult, ItemPart, ItemsEvent, MenuReplace,
    MenuSlotPlace, ModContainer, RegisterCommandsEvent, Registrar, RegistrationContext,
    RenderShape, RunModCommandEvent, Screen, ScreenEvent, ServerHost, Text, UseItemEvent,
    UseItemOnEvent,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
struct Mod;

struct BackpackBlock;
struct BackpackItem;

static UPGRADES: Mutex<BTreeMap<u128, Vec<UpgradeKind>>> = Mutex::new(BTreeMap::new());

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

fn tier_columns(tier: BackpackTier) -> usize {
    match tier {
        BackpackTier::Leather | BackpackTier::Copper | BackpackTier::Iron => 9,
        BackpackTier::Gold => 14,
        BackpackTier::Diamond => 18,
        BackpackTier::Netherite => 20,
    }
}

fn screen_for_tier(tier: BackpackTier) -> Screen {
    let total = tier.inventory_slots();
    let cols = tier_columns(tier);
    let rows = total.div_ceil(cols);
    let width = (cols as f32) * 18.0 + 16.0;
    let inventory_y = 18.0 + (rows as f32) * 18.0 + 14.0;
    let height = inventory_y + 82.0;
    let inventory_x = ((width - 162.0) * 0.5).floor().max(8.0);

    let slots = (0..total)
        .map(|i| {
            let col = i % cols;
            let row = i / cols;
            Some([8.0 + (col as f32) * 18.0, 18.0 + (row as f32) * 18.0])
        })
        .collect();

    Screen {
        width,
        height,
        slots,
        inventory_y,
        inventory_x,
        own_labels: false,
        own_background: false,
        recipe_book: None,
        recipe_book_toggle: None,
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
            let id = format!("backpacks_lite:{}", tier.block_id());
            let slots = tier.inventory_slots();
            let all_slots: Vec<usize> = (0..slots).collect();
            let block_key = registrar.block_key(&id);
            registrar.block_container(
                &block_key,
                ModContainer {
                    slots,
                    faces: std::array::from_fn(|_| all_slots.clone()),
                    inputs: all_slots.clone(),
                    outputs: all_slots,
                    menu: Some(id.clone()),
                },
            );

            let item_key = registrar.item_key(&id);
            registrar.item_container(&item_key, move |_: &dyn Host| Some(slots as u32));
            registrar.item_part(item_key, BackpackItem);
        }
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("bp info"));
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
                let count = UPGRADES
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get(&uuid)
                    .map_or(0, Vec::len);
                let _ = host.commands().feedback(Text::literal(format!(
                    "Backpacks Lite: clique direito com qualquer mochila na mão ou no chão para abrir. Upgrades ativos: {count}."
                )));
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
                UPGRADES
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .entry(uuid)
                    .or_default()
                    .push(kind);
                let _ = host
                    .commands()
                    .feedback(Text::literal(format!("Backpacks Lite: upgrade {:?} ativado!", kind)));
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
        let player = server.player(event.player)?;
        let menu_id = format!("backpacks_lite:{}", tier.block_id());
        let menu_key = server
            .menu_keys()
            .into_iter()
            .find(|k| k.id(server) == menu_id)?;

        if let Ok(Some(window)) = player.open_mod_menu(
            server,
            menu_key,
            Text::literal(tier_label(tier)),
            Vec::new(),
            None,
            MenuReplace::CloseFirst,
        ) {
            let places: Vec<MenuSlotPlace> = (0..tier.inventory_slots())
                .map(|slot| MenuSlotPlace::HeldItem {
                    hand: event.hand,
                    slot,
                })
                .collect();
            let _ = player.back_mod_menu_slots(server, window, places);
            return Some(InteractionResult::Success);
        }
        None
    }
}

#[mod_api::horizon_part]
impl BlockPart for BackpackBlock {
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let held_id = event.click.stack.map(|s| s.item().id(host))?;
        let kind = UpgradeKind::parse(&held_id)?;
        let player = host.players().acting_player()?;
        UPGRADES
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(player.uuid())
            .or_default()
            .push(kind);
        let _ = player.tell(host, Text::literal(format!("Mochila: upgrade {:?} instalado!", kind)));
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for BackpackBlock {
    fn screen(&self, _: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        let tier = BackpackTier::parse(event.block)?;
        Some(screen_for_tier(tier))
    }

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

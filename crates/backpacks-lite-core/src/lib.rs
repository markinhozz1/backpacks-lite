//! Regras puras do Backpacks Lite, inspiradas no Sophisticated Backpacks (`26.3-3.26.23`).
//!
//! Este crate não depende do Horizon nem do Minecraft. Ele modela os 6 tiers
//! de mochila, slots de inventário e de upgrades, multiplicadores de pilha,
//! filtros, compactação 2x2/3x3, void e alimentação automática.

#![forbid(unsafe_code)]

mod backpack;
mod compacting;
mod tier;
mod upgrade;

pub use backpack::{Backpack, BackpackError, InsertOutcome, Stack};
pub use compacting::{compacting_rules, CompactRule};
pub use tier::BackpackTier;
pub use upgrade::{FilterMode, Upgrade, UpgradeKind};

/// Tamanho base de pilha no Minecraft.
pub const BASE_STACK_SIZE: u32 = 64;

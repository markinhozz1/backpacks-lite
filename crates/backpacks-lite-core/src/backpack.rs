//! Estado completo de uma mochila: slots, upgrades, inserção, extração e compactação.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::compacting::find_compact_rule;
use crate::tier::BackpackTier;
use crate::upgrade::{FilterMode, Upgrade, UpgradeKind};
use crate::BASE_STACK_SIZE;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack {
    pub id: String,
    pub count: u32,
}

impl Stack {
    #[must_use]
    pub fn new(id: impl Into<String>, count: u32) -> Self {
        Self {
            id: id.into(),
            count,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackpackError {
    NoUpgradeSlot,
    InvalidSlot(usize),
    EmptySlot(usize),
}

impl fmt::Display for BackpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoUpgradeSlot => f.write_str("sem slot de upgrade disponível neste tier"),
            Self::InvalidSlot(s) => write!(f, "slot {s} fora do limite da mochila"),
            Self::EmptySlot(s) => write!(f, "slot {s} está vazio"),
        }
    }
}

impl std::error::Error for BackpackError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertOutcome {
    pub inserted: u32,
    pub voided: u32,
    pub remaining: u32,
    pub compacted_into: Option<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backpack {
    pub tier: BackpackTier,
    pub slots: Vec<Option<Stack>>,
    pub upgrades: Vec<Upgrade>,
}

impl Backpack {
    #[must_use]
    pub fn new(tier: BackpackTier) -> Self {
        Self {
            tier,
            slots: vec![None; tier.inventory_slots()],
            upgrades: Vec::new(),
        }
    }

    #[must_use]
    pub fn stack_multiplier(&self) -> u32 {
        self.upgrades
            .iter()
            .filter(|u| u.enabled)
            .fold(1u32, |acc, u| acc.saturating_mul(u.kind.stack_multiplier()))
    }

    #[must_use]
    pub fn max_stack_size(&self) -> u32 {
        BASE_STACK_SIZE.saturating_mul(self.stack_multiplier())
    }

    #[must_use]
    pub fn used_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub fn install_upgrade(&mut self, upgrade: Upgrade) -> Result<(), BackpackError> {
        if self.upgrades.len() >= self.tier.upgrade_slots() {
            return Err(BackpackError::NoUpgradeSlot);
        }
        self.upgrades.push(upgrade);
        Ok(())
    }

    #[must_use]
    pub fn has_enabled_upgrade(&self, kind: UpgradeKind) -> bool {
        self.upgrades.iter().any(|u| u.enabled && u.kind == kind)
    }

    /// Verifica se o Void Upgrade está ativo e deve destruir este item.
    #[must_use]
    pub fn should_void(&self, item_id: &str) -> bool {
        self.upgrades.iter().any(|u| {
            u.enabled
                && u.kind == UpgradeKind::Void
                && match u.filter_mode {
                    FilterMode::Allow => u.filter_items.iter().any(|id| id == item_id),
                    FilterMode::Block => !u.filter_items.iter().any(|id| id == item_id),
                }
        })
    }

    /// Insere `count` unidades de `item_id` respeitando multiplicador de pilha,
    /// Void Upgrade e Compacting Upgrade.
    pub fn insert_item(&mut self, item_id: &str, count: u32) -> InsertOutcome {
        if count == 0 {
            return InsertOutcome {
                inserted: 0,
                voided: 0,
                remaining: 0,
                compacted_into: None,
            };
        }

        if self.should_void(item_id) {
            return InsertOutcome {
                inserted: 0,
                voided: count,
                remaining: 0,
                compacted_into: None,
            };
        }

        let max_stack = self.max_stack_size();
        let mut left = count;

        // 1. Preenche pilhas existentes do mesmo item.
        for slot in &mut self.slots {
            if left == 0 {
                break;
            }
            if let Some(stack) = slot {
                if stack.id == item_id && stack.count < max_stack {
                    let add = left.min(max_stack - stack.count);
                    stack.count += add;
                    left -= add;
                }
            }
        }

        // 2. Usa slots vazios.
        for slot in &mut self.slots {
            if left == 0 {
                break;
            }
            if slot.is_none() {
                let add = left.min(max_stack);
                *slot = Some(Stack::new(item_id, add));
                left -= add;
            }
        }

        let inserted = count - left;
        let compacted_into = if self.has_enabled_upgrade(UpgradeKind::Compacting) {
            self.try_compact(item_id)
        } else {
            None
        };

        InsertOutcome {
            inserted,
            voided: 0,
            remaining: left,
            compacted_into,
        }
    }

    fn try_compact(&mut self, item_id: &str) -> Option<(String, u32)> {
        let rule = find_compact_rule(item_id)?;
        let total: u32 = self
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|s| s.id == item_id)
            .map(|s| s.count)
            .sum();
        let outputs = total / rule.input_count;
        if outputs == 0 {
            return None;
        }
        let mut to_consume = outputs * rule.input_count;
        for slot in &mut self.slots {
            if to_consume == 0 {
                break;
            }
            if let Some(stack) = slot {
                if stack.id == item_id {
                    let take = to_consume.min(stack.count);
                    stack.count -= take;
                    to_consume -= take;
                    if stack.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
        let outcome = self.insert_item(rule.output, outputs);
        Some((rule.output.to_string(), outcome.inserted))
    }

    pub fn take_from_slot(&mut self, slot_idx: usize, amount: u32) -> Result<Stack, BackpackError> {
        let slot = self
            .slots
            .get_mut(slot_idx)
            .ok_or(BackpackError::InvalidSlot(slot_idx))?;
        let Some(stack) = slot else {
            return Err(BackpackError::EmptySlot(slot_idx));
        };
        let take = amount.min(stack.count);
        let taken = Stack::new(stack.id.clone(), take);
        stack.count -= take;
        if stack.count == 0 {
            *slot = None;
        }
        Ok(taken)
    }

    /// Consome 1 item de comida quando o Feeding Upgrade está instalado.
    pub fn feed_one(&mut self, food_items: &[&str]) -> Option<String> {
        if !self.has_enabled_upgrade(UpgradeKind::Feeding) {
            return None;
        }
        for slot in &mut self.slots {
            if let Some(stack) = slot {
                if food_items.contains(&stack.id.as_str()) {
                    let id = stack.id.clone();
                    stack.count -= 1;
                    if stack.count == 0 {
                        *slot = None;
                    }
                    return Some(id);
                }
            }
        }
        None
    }
}

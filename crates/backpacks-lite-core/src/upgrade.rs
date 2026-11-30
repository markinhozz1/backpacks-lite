//! Upgrades de mochila, multiplicadores de pilha e filtros.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpgradeKind {
    Pickup,
    Filter,
    Magnet,
    Feeding,
    Compacting,
    Void,
    StackTier1,
    StackTier2,
    StackTier3,
    StackTier4,
}

impl UpgradeKind {
    #[must_use]
    pub const fn stack_multiplier(self) -> u32 {
        match self {
            Self::StackTier1 => 2,
            Self::StackTier2 => 4,
            Self::StackTier3 => 8,
            Self::StackTier4 => 16,
            _ => 1,
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let short = name.rsplit(':').next().unwrap_or(name);
        match short {
            "pickup" | "pickup_upgrade" => Some(Self::Pickup),
            "filter" | "filter_upgrade" => Some(Self::Filter),
            "magnet" | "magnet_upgrade" => Some(Self::Magnet),
            "feeding" | "feeding_upgrade" => Some(Self::Feeding),
            "compacting" | "compacting_upgrade" => Some(Self::Compacting),
            "void" | "void_upgrade" => Some(Self::Void),
            "stack1" | "stack_upgrade_tier_1" => Some(Self::StackTier1),
            "stack2" | "stack_upgrade_tier_2" => Some(Self::StackTier2),
            "stack3" | "stack_upgrade_tier_3" => Some(Self::StackTier3),
            "stack4" | "stack_upgrade_tier_4" => Some(Self::StackTier4),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterMode {
    Allow,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upgrade {
    pub kind: UpgradeKind,
    pub enabled: bool,
    pub filter_mode: FilterMode,
    pub filter_items: Vec<String>,
}

impl Upgrade {
    #[must_use]
    pub fn new(kind: UpgradeKind) -> Self {
        Self {
            kind,
            enabled: true,
            filter_mode: FilterMode::Block,
            filter_items: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_filter(mut self, mode: FilterMode, items: Vec<String>) -> Self {
        self.filter_mode = mode;
        self.filter_items = items;
        self
    }

    #[must_use]
    pub fn matches_item(&self, item_id: &str) -> bool {
        let listed = self.filter_items.iter().any(|id| id == item_id);
        match self.filter_mode {
            FilterMode::Allow => listed,
            FilterMode::Block => !listed,
        }
    }
}

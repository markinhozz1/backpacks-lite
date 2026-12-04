//! Tiers de mochila e respectivas capacidades de inventário e upgrades.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackpackTier {
    Leather,
    Copper,
    Iron,
    Gold,
    Diamond,
    Netherite,
}

impl BackpackTier {
    pub const ALL: [Self; 6] = [
        Self::Leather,
        Self::Copper,
        Self::Iron,
        Self::Gold,
        Self::Diamond,
        Self::Netherite,
    ];

    /// Quantidade de slots de inventário de cada tier.
    #[must_use]
    pub const fn inventory_slots(self) -> usize {
        match self {
            Self::Leather => 27,
            Self::Copper => 36,
            Self::Iron => 54,
            Self::Gold => 81,
            Self::Diamond => 108,
            Self::Netherite => 120,
        }
    }

    /// Quantidade de slots de upgrade de cada tier.
    #[must_use]
    pub const fn upgrade_slots(self) -> usize {
        match self {
            Self::Leather | Self::Copper => 1,
            Self::Iron => 2,
            Self::Gold => 3,
            Self::Diamond => 5,
            Self::Netherite => 7,
        }
    }

    #[must_use]
    pub const fn block_id(self) -> &'static str {
        match self {
            Self::Leather => "backpack",
            Self::Copper => "copper_backpack",
            Self::Iron => "iron_backpack",
            Self::Gold => "gold_backpack",
            Self::Diamond => "diamond_backpack",
            Self::Netherite => "netherite_backpack",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let short = name.rsplit(':').next().unwrap_or(name);
        match short {
            "backpack" | "leather" => Some(Self::Leather),
            "copper_backpack" | "copper" => Some(Self::Copper),
            "iron_backpack" | "iron" => Some(Self::Iron),
            "gold_backpack" | "golden" | "gold" => Some(Self::Gold),
            "diamond_backpack" | "diamond" => Some(Self::Diamond),
            "netherite_backpack" | "netherite" => Some(Self::Netherite),
            _ => None,
        }
    }
}

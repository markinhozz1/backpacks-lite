//! Regras de compactação 2x2 e 3x3 para o Compacting Upgrade.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactRule {
    pub input: &'static str,
    pub input_count: u32,
    pub output: &'static str,
}

const RULES: &[CompactRule] = &[
    CompactRule {
        input: "minecraft:iron_ingot",
        input_count: 9,
        output: "minecraft:iron_block",
    },
    CompactRule {
        input: "minecraft:gold_ingot",
        input_count: 9,
        output: "minecraft:gold_block",
    },
    CompactRule {
        input: "minecraft:copper_ingot",
        input_count: 9,
        output: "minecraft:copper_block",
    },
    CompactRule {
        input: "minecraft:diamond",
        input_count: 9,
        output: "minecraft:diamond_block",
    },
    CompactRule {
        input: "minecraft:emerald",
        input_count: 9,
        output: "minecraft:emerald_block",
    },
    CompactRule {
        input: "minecraft:coal",
        input_count: 9,
        output: "minecraft:coal_block",
    },
    CompactRule {
        input: "minecraft:redstone",
        input_count: 9,
        output: "minecraft:redstone_block",
    },
    CompactRule {
        input: "minecraft:lapis_lazuli",
        input_count: 9,
        output: "minecraft:lapis_block",
    },
    CompactRule {
        input: "minecraft:clay_ball",
        input_count: 4,
        output: "minecraft:clay",
    },
    CompactRule {
        input: "minecraft:snowball",
        input_count: 4,
        output: "minecraft:snow_block",
    },
    CompactRule {
        input: "minecraft:glowstone_dust",
        input_count: 4,
        output: "minecraft:glowstone",
    },
];

#[must_use]
pub fn compacting_rules() -> &'static [CompactRule] {
    RULES
}

#[must_use]
pub fn find_compact_rule(item_id: &str) -> Option<CompactRule> {
    RULES.iter().copied().find(|rule| rule.input == item_id)
}

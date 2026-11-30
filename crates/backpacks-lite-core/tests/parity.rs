use backpacks_lite_core::{
    Backpack, BackpackError, BackpackTier, FilterMode, Upgrade, UpgradeKind,
};

#[test]
fn backpack_tiers_match_inventory_and_upgrade_slots() {
    let expected = [
        (BackpackTier::Leather, 27, 1),
        (BackpackTier::Copper, 36, 1),
        (BackpackTier::Iron, 54, 2),
        (BackpackTier::Gold, 81, 3),
        (BackpackTier::Diamond, 108, 5),
        (BackpackTier::Netherite, 120, 7),
    ];
    for (tier, inv, upg) in expected {
        let bp = Backpack::new(tier);
        assert_eq!(bp.slots.len(), inv);
        assert_eq!(bp.tier.upgrade_slots(), upg);
        assert_eq!(bp.max_stack_size(), 64);
    }
}

#[test]
fn stack_upgrades_multiply_stack_limit_and_respect_upgrade_slots() {
    let mut bp = Backpack::new(BackpackTier::Iron); // 2 upgrade slots
    bp.install_upgrade(Upgrade::new(UpgradeKind::StackTier2))
        .unwrap();
    bp.install_upgrade(Upgrade::new(UpgradeKind::StackTier4))
        .unwrap();
    assert_eq!(
        bp.install_upgrade(Upgrade::new(UpgradeKind::Pickup)),
        Err(BackpackError::NoUpgradeSlot)
    );
    // 4x * 16x = 64x => 64 * 64 = 4096 por slot
    assert_eq!(bp.stack_multiplier(), 64);
    assert_eq!(bp.max_stack_size(), 4096);

    let out = bp.insert_item("minecraft:cobblestone", 5000);
    assert_eq!(out.inserted, 5000);
    assert_eq!(bp.used_slots(), 2);
    assert_eq!(bp.slots[0].as_ref().unwrap().count, 4096);
    assert_eq!(bp.slots[1].as_ref().unwrap().count, 904);
}

#[test]
fn compacting_upgrade_compresses_ingots_into_blocks() {
    let mut bp = Backpack::new(BackpackTier::Leather);
    bp.install_upgrade(Upgrade::new(UpgradeKind::Compacting))
        .unwrap();

    let out = bp.insert_item("minecraft:iron_ingot", 20);
    assert_eq!(
        out.compacted_into,
        Some(("minecraft:iron_block".to_string(), 2))
    );
    assert_eq!(bp.slots[0].as_ref().unwrap().id, "minecraft:iron_ingot");
    assert_eq!(bp.slots[0].as_ref().unwrap().count, 2);
    assert_eq!(bp.slots[1].as_ref().unwrap().id, "minecraft:iron_block");
    assert_eq!(bp.slots[1].as_ref().unwrap().count, 2);
}

#[test]
fn void_upgrade_destroys_filtered_items() {
    let mut bp = Backpack::new(BackpackTier::Copper);
    bp.install_upgrade(
        Upgrade::new(UpgradeKind::Void).with_filter(
            FilterMode::Allow,
            vec!["minecraft:cobblestone".to_string()],
        ),
    )
    .unwrap();

    let voided = bp.insert_item("minecraft:cobblestone", 64);
    assert_eq!(voided.voided, 64);
    assert_eq!(voided.inserted, 0);
    assert_eq!(bp.used_slots(), 0);

    let kept = bp.insert_item("minecraft:diamond", 5);
    assert_eq!(kept.voided, 0);
    assert_eq!(kept.inserted, 5);
    assert_eq!(bp.used_slots(), 1);
}

#[test]
fn take_from_slot_and_feeding_upgrade_work() {
    let mut bp = Backpack::new(BackpackTier::Iron);
    bp.install_upgrade(Upgrade::new(UpgradeKind::Feeding))
        .unwrap();
    bp.insert_item("minecraft:cooked_beef", 3);

    let fed = bp.feed_one(&["minecraft:cooked_beef", "minecraft:bread"]);
    assert_eq!(fed.as_deref(), Some("minecraft:cooked_beef"));
    assert_eq!(bp.slots[0].as_ref().unwrap().count, 2);

    let taken = bp.take_from_slot(0, 2).unwrap();
    assert_eq!(taken.count, 2);
    assert!(bp.slots[0].is_none());
}

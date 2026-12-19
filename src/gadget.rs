//! The Mining Gadget's glue: the component data it keeps, the FE capability, the
//! laser's target read, the tooltip and the `/mininggadgets` bodies.
//!
//! Every rule lives in [`crate::runtime`] (the retired bundle's `runtime.rs`,
//! byte-identical); this file reads the game, calls it and writes the result
//! back. Its tests pin what it *keeps*: the `minecraft:custom_data` codec 0.1.0
//! wrote (so a gadget made before the migration keeps its charge, its upgrades
//! and its range), the tool stack's 26.3 enchantment patch, and the exact line
//! `/mininggadgets info` prints.
//!
//! What the retired bundle did through the engine's own item-energy helpers
//! (API 307, the int `horizon_energy` in the stack's `minecraft:custom_data`) is
//! here a declared `Capabilities.Energy.ITEM` handler, [`GadgetEnergy`], over
//! that same key — so a charger from another mod still fills the gadget and the
//! charge stays where 0.1.0 wrote it.
use std::convert::Infallible;

use mod_api::{
    BlockFace, ClientHost, Compound, EnergyHandler, Flow, GameMode, Hand, Host, HostBlockStates,
    HostSide, HostTransaction, InteractionResult, ItemPlace, ItemStack, LevelRef, PlayerRef,
    RightClickBlockEvent, ServerHost, Tag, Text, TooltipEvent, Transaction, UseItemEvent,
};

use crate::runtime::{
    Candidate, FREEZE_COST, FreezeOutcome, LIGHT_COST, MIN_BEAM_RANGE, Pos, SizeMode, UpgradeEntry,
    affordable, bar_damage_for, break_ticks, capacity, clamp_range, collect, cost_per_block,
    energy_after_extract, energy_after_insert, facing_from_yaw, freeze_outcome, freezing_active,
    is_valid, light_cell, light_placer_active, light_places, max_range, reserve, tier,
};

/// The three gadget tiers of the jar, all the same item class upstream.
pub(crate) const GADGETS: [&str; 3] = [
    "mininggadgets:mininggadget",
    "mininggadgets:mininggadget_fancy",
    "mininggadgets:mininggadget_simple",
];

/// The gadget's upgrade list, as `UpgradeTools` keeps `UPGRADE_DATA`.
pub(crate) const UPGRADES: &str = "mininggadgets:upgrades";
/// The gadget's chosen mining range (`MiningProperties.RANGE`).
pub(crate) const RANGE: &str = "mininggadgets:range";
/// The FE buffer's key inside `minecraft:custom_data`, the shape API 307 wrote.
pub(crate) const ENERGY: &str = "horizon_energy";
/// The component every one of those keys lives in.
pub(crate) const CUSTOM_DATA: &str = "minecraft:custom_data";
/// One upgrade entry's name.
const NAME: &str = "name";
/// Whether the player left that upgrade active.
const ACTIVE: &str = "active";

/// Whether `item` is one of the gadget tiers.
pub(crate) fn is_gadget(item: &str) -> bool {
    GADGETS.contains(&item)
}

/// The upgrades a gadget's `minecraft:custom_data` carries, in the order they
/// were installed (`UpgradeTools.getUpgradesNBT`).
pub(crate) fn read_upgrades(data: &Compound) -> Vec<UpgradeEntry> {
    let Some(Tag::List(entries)) = data.get(&UPGRADES.into()) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let Tag::Compound(fields) = entry else {
                return None;
            };
            let Tag::String(name) = fields.get(&NAME.into())? else {
                return None;
            };
            let active = !matches!(fields.get(&ACTIVE.into()), Some(Tag::Byte(0)));
            Some(UpgradeEntry {
                name: name.to_string_lossy(),
                active,
            })
        })
        .collect()
}

/// Write the upgrade list back, as `UpgradeTools.setUpgradesNBT` lays it out: a
/// list of `{name, active}`, and no key at all for an empty list.
pub(crate) fn write_upgrades(data: &mut Compound, upgrades: &[UpgradeEntry]) {
    if upgrades.is_empty() {
        data.remove(&UPGRADES.into());
        return;
    }
    let list: Vec<Tag> = upgrades
        .iter()
        .map(|entry| {
            Tag::compound([
                (NAME, Tag::String(entry.name.as_str().into())),
                (ACTIVE, Tag::Byte(i8::from(entry.active))),
            ])
        })
        .collect();
    data.insert(UPGRADES.into(), Tag::List(list));
}

/// The mining range the gadget carries (`MiningProperties.RANGE`), 1 by default.
pub(crate) fn read_range(data: &Compound) -> i32 {
    match data.get(&RANGE.into()) {
        Some(Tag::Int(range)) => *range,
        _ => 1,
    }
}

/// The gadget's filter list key inside `minecraft:custom_data`.
pub(crate) const FILTERS: &str = "mininggadgets:filters";
/// The gadget's filter mode key (`isWhitelist` upstream; absent is whitelist).
pub(crate) const FILTER_WHITELIST: &str = "mininggadgets:filter_whitelist";

/// The filter item ids a gadget carries, in the order they were added.
pub(crate) fn read_filters(data: &Compound) -> Vec<String> {
    let Some(Tag::List(entries)) = data.get(&FILTERS.into()) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match entry {
            Tag::String(id) => Some(id.to_string_lossy()),
            _ => None,
        })
        .collect()
}

/// Write the filter list; an empty list removes the key.
pub(crate) fn write_filters(data: &mut Compound, filters: &[String]) {
    if filters.is_empty() {
        data.remove(&FILTERS.into());
        return;
    }
    let list: Vec<Tag> = filters
        .iter()
        .map(|id| Tag::String(id.as_str().into()))
        .collect();
    data.insert(FILTERS.into(), Tag::List(list));
}

/// The filter mode: whitelist unless the byte says blacklist (upstream
/// `getWhiteList` defaults to true).
pub(crate) fn read_whitelist(data: &Compound) -> bool {
    !matches!(data.get(&FILTER_WHITELIST.into()), Some(Tag::Byte(0)))
}

/// Write the filter mode byte.
pub(crate) fn write_whitelist(data: &mut Compound, whitelist: bool) {
    data.insert(FILTER_WHITELIST.into(), Tag::Byte(i8::from(whitelist)));
}

/// Write the range; 1 is the default and removes the key, as 0.1.0 wrote it.
pub(crate) fn write_range(data: &mut Compound, range: i32) {
    if range == 1 {
        data.remove(&RANGE.into());
    } else {
        data.insert(RANGE.into(), Tag::Int(range));
    }
}

/// The FE one gadget holds: the int `horizon_energy`, 0 when it holds none,
/// clamped to the capacity its installed battery tier sets.
pub(crate) fn energy_of(data: &Compound) -> i32 {
    let cap = capacity(&read_upgrades(data));
    match data.get(&ENERGY.into()) {
        Some(Tag::Int(energy)) => (*energy).clamp(0, cap),
        _ => 0,
    }
}

/// Keep `energy` as the gadget's charge, clamped to the buffer its upgrades
/// set; 0 removes the key, so a flat gadget is the data of a new one again.
pub(crate) fn apply_energy(data: &mut Compound, energy: i32) {
    let cap = capacity(&read_upgrades(data));
    match energy.clamp(0, cap) {
        0 => {
            data.remove(&ENERGY.into());
        }
        energy => {
            data.insert(ENERGY.into(), Tag::Int(energy));
        }
    }
}

/// The upgrades `/mininggadgets info` lists: `empty`, or the names in order with
/// an inactive one marked `(off)`.
pub(crate) fn upgrades_summary(upgrades: &[UpgradeEntry]) -> String {
    if upgrades.is_empty() {
        return "empty".to_owned();
    }
    upgrades
        .iter()
        .map(|entry| {
            if entry.active {
                entry.name.clone()
            } else {
                format!("{} (off)", entry.name)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What `/mininggadgets info` reports, as the in-game check reads it.
pub(crate) struct Sight {
    pub(crate) energy: i32,
    pub(crate) cost: i32,
    pub(crate) range: i32,
    pub(crate) max_range: i32,
    pub(crate) upgrades: Vec<UpgradeEntry>,
    pub(crate) time: i64,
}

impl Sight {
    /// The gadget's answers for a stack, read out of its own component data.
    fn of(stack: &ItemStack, time: i64) -> Self {
        Self::of_data(&custom_data_of(stack), time)
    }

    /// The same, from the component data alone (what the tests can build).
    fn of_data(data: &Compound, time: i64) -> Self {
        let upgrades = read_upgrades(data);
        Self {
            energy: energy_of(data),
            cost: cost_per_block(&upgrades),
            range: clamp_range(read_range(data).min(max_range(&upgrades))),
            max_range: max_range(&upgrades),
            upgrades,
            time,
        }
    }

    /// The report line. Its text is the retired bundle's, so the assertions the
    /// in-game check makes still match.
    pub(crate) fn line(&self) -> String {
        format!(
            "Mining Gadget: {}/{} FE, per block {}, range {} of {}, upgrades {}, t={}",
            self.energy,
            capacity(&self.upgrades),
            self.cost,
            self.range,
            self.max_range,
            upgrades_summary(&self.upgrades),
            self.time
        )
    }
}

// ---------------------------------------------------------------------------
// The stack's `minecraft:custom_data`, read and written whole
// ---------------------------------------------------------------------------

/// The `minecraft:custom_data` compound of `stack`, empty when it carries none.
pub(crate) fn custom_data_of(stack: &ItemStack) -> Compound {
    match data_value(stack) {
        Some(Tag::Compound(data)) => data,
        _ => Compound::new(),
    }
}

/// The stack's `minecraft:custom_data` value, as the component the game keeps.
fn data_value(stack: &ItemStack) -> Option<Tag> {
    stack
        .components()?
        .as_nbt()
        .get(&CUSTOM_DATA.into())
        .cloned()
}

/// Replace `stack`'s `minecraft:custom_data` with `data` (removed when empty),
/// keeping every other component: the 0.1.0 `set_other` wrote one key, so the
/// keys beside it must survive.
pub(crate) fn write_custom_data(stack: &mut ItemStack, data: Compound) {
    let mut patch = Compound::new();
    if data.is_empty() {
        let removal = format!("!{CUSTOM_DATA}");
        patch.insert(removal.as_str().into(), Tag::Compound(Compound::new()));
    } else {
        patch.insert(CUSTOM_DATA.into(), Tag::Compound(data));
    }
    let _ = stack.apply_components(&patch);
}

/// Change `stack`'s component data and mirror the charge onto its bar, which is
/// the durability bar upstream's `getBarWidth` draws from the FE buffer.
fn edit_data(stack: &mut ItemStack, change: impl FnOnce(&mut Compound)) {
    let mut data = custom_data_of(stack);
    change(&mut data);
    let energy = energy_of(&data);
    let cap = capacity(&read_upgrades(&data));
    write_custom_data(stack, data);
    stack.set_damage(bar_damage_for(energy, cap));
}

/// One item of `stack` (a stack of one) with `amount` more or fewer FE: what it
/// moved. `applied` is the item's new energy.
fn moved_toward(stack: &mut ItemStack, target: i32) -> i32 {
    let before = energy_of(&custom_data_of(stack));
    edit_data(stack, |data| apply_energy(data, target));
    energy_of(&custom_data_of(stack)) - before
}

// ---------------------------------------------------------------------------
// The item energy capability (`Capabilities.Energy.ITEM`, API 307)
// ---------------------------------------------------------------------------

/// The gadget's FE buffer as `Capabilities.Energy.ITEM`: the capacity its
/// installed battery tier sets (1,000,000 FE without one), as much per call as
/// the buffer's room or contents, kept in the item where it lives
/// (the write rewrites that item in the caller's transaction).
pub(crate) struct GadgetEnergy {
    place: ItemPlace,
}

impl GadgetEnergy {
    /// The buffer of the gadget at `place`.
    pub(crate) fn new(place: ItemPlace) -> Self {
        Self { place }
    }

    /// The capacity the gadget at the place carries (its battery tier's).
    fn capacity_at(&self, host: &mut dyn ServerHost) -> i32 {
        match self.place.stack(host) {
            Some(stack) => capacity(&read_upgrades(&custom_data_of(&stack))),
            None => capacity(&[]),
        }
    }

    /// What the gadget at the place holds now.
    fn held(&self, host: &mut dyn ServerHost) -> i32 {
        self.place
            .stack(host)
            .map_or(0, |stack| energy_of(&custom_data_of(&stack)))
    }

    /// Move the gadget to `target` FE and answer how much that moved (negative
    /// when it drained), or 0 when the write was refused.
    ///
    /// A held gadget is written through its inventory slot. `ItemPlace::edit` exchanges the stack
    /// with itself, and the engine makes that a no-op for a player's hand: a creative hand "gives
    /// without losing any" (infinite materials), and in survival the exchange's own transaction left
    /// the charge where it was — a `/mininggadgets energy` command answered 10000 and the next
    /// `/mininggadgets info` read 0. The slot write is the one the in-game leg keeps.
    fn move_to(&self, host: &mut dyn ServerHost, tx: &Transaction, target: i32) -> i32 {
        if let ItemPlace::PlayerHand { player, hand } = self.place {
            let Some(owner) = host.player(player) else {
                return 0;
            };
            let Some(mut stack) = self.place.stack(host) else {
                return 0;
            };
            let moved = moved_toward(&mut stack, target);
            if moved == 0 {
                return 0;
            }
            let slot = match hand {
                Hand::Main => u32::try_from(owner.selected_slot(&*host).unwrap_or(0)).unwrap_or(0),
                _ => 40,
            };
            let _ = owner.set_inventory_slot(host, slot, Some(stack));
            return moved;
        }
        let mut moved = 0;
        let went = self.place.edit(host, tx, |stack| {
            moved = moved_toward(stack, target);
        });
        if went { moved } else { 0 }
    }
}

impl EnergyHandler for GadgetEnergy {
    fn amount(&self, host: &mut dyn ServerHost) -> u32 {
        u32::try_from(self.held(host)).unwrap_or(0)
    }

    fn capacity(&self, host: &mut dyn ServerHost) -> u32 {
        u32::try_from(self.capacity_at(host)).unwrap_or(u32::MAX)
    }

    fn insert(&self, host: &mut dyn ServerHost, tx: &Transaction, amount: u32) -> u32 {
        let held = self.held(host);
        let cap = self.capacity_at(host);
        let room = cap.saturating_sub(held);
        let went = i32::try_from(amount).unwrap_or(i32::MAX).min(cap).min(room);
        if went <= 0 {
            return 0;
        }
        u32::try_from(self.move_to(host, tx, held + went)).unwrap_or(0)
    }

    fn extract(&self, host: &mut dyn ServerHost, tx: &Transaction, amount: u32) -> u32 {
        let held = self.held(host);
        let cap = self.capacity_at(host);
        let took = i32::try_from(amount).unwrap_or(i32::MAX).min(cap).min(held);
        if took <= 0 {
            return 0;
        }
        u32::try_from(-self.move_to(host, tx, held - took)).unwrap_or(0)
    }
}

/// Pay `cost` FE out of the gadget at `place`; false when it cannot pay all of
/// it (nothing is spent then).
fn spend(host: &mut dyn ServerHost, place: &ItemPlace, cost: i32) -> bool {
    if cost <= 0 {
        return true;
    }
    let Some(energy) = place.capability(host, &mod_api::ITEM_ENERGY) else {
        return false;
    };
    let want = u32::try_from(cost).unwrap_or(u32::MAX);
    let took = host
        .transaction(|host, tx| Ok::<u32, Infallible>(energy.extract(host, tx, want)))
        .unwrap_or(0);
    if i32::try_from(took).unwrap_or(0) >= cost {
        return true;
    }
    // Short by a part: the buffer gave what it had, so give it back.
    let _ = host.transaction(|host, tx| Ok::<u32, Infallible>(energy.insert(host, tx, took)));
    false
}

/// Take up to `want` FE from the gadget at `place`, returning what was
/// actually taken (less when the buffer runs out mid-operation, as the
/// freezing charge does per converted cell).
fn charge_up_to(host: &mut dyn ServerHost, place: &ItemPlace, want: i32) -> i32 {
    if want <= 0 {
        return 0;
    }
    let Some(energy) = place.capability(host, &mod_api::ITEM_ENERGY) else {
        return 0;
    };
    let amount = u32::try_from(want).unwrap_or(u32::MAX);
    let took = host
        .transaction(|host, tx| Ok::<u32, Infallible>(energy.extract(host, tx, amount)))
        .unwrap_or(0);
    i32::try_from(took).unwrap_or(0)
}

/// `RenderBlockTileEntity.freeze` reads: snapshotting one neighbour cell's
/// freeze outcome before its block breaks. The snapshot is taken before the
/// destroy because this engine ticks fluids synchronously during the
/// break's neighbour updates — a flowing neighbour drains into the broken
/// cell before a post-break read could see it, where upstream's
/// tick-scheduled flow still shows it. Conversions are applied only when
/// the break succeeds, so a refused target freezes nothing.
fn freeze_snapshot(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
) -> Vec<(Pos, FreezeOutcome)> {
    const DIRS: [Pos; 6] = [
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
        [-1, 0, 0],
        [1, 0, 0],
    ];
    let mut snapshot = Vec::new();
    for dir in DIRS {
        let npos = [pos[0] + dir[0], pos[1] + dir[1], pos[2] + dir[2]];
        let Some(fluid) = level.fluid_state(&*host, npos) else {
            continue;
        };
        if fluid.is_empty() {
            continue;
        }
        let waterlogged =
            level.block_property(&*host, npos, "waterlogged").as_deref() == Some("true");
        let block_id = level
            .block(&*host, npos)
            .map(|block| block.id(&*host).to_owned());
        let fluid_id = match block_id.as_deref() {
            Some(id @ ("minecraft:water" | "minecraft:lava")) => id,
            _ if waterlogged => "minecraft:water",
            _ => "",
        };
        let outcome = freeze_outcome(fluid_id, fluid.is_source(), waterlogged);
        if outcome != FreezeOutcome::None {
            snapshot.push((npos, outcome));
        }
    }
    snapshot
}

/// Apply a freeze snapshot after its block broke: each cell converts —
/// still water to packed ice, still lava to obsidian, flowing either to
/// cobblestone, a waterlogged block merely loses its water — at
/// `FREEZE_COST` FE per converted cell, charged before the write as
/// upstream drains first. Conversions stop when the buffer empties
/// (upstream's negative-energy tail is the recorded correction: nothing
/// converts for free).
fn apply_freeze(
    host: &mut dyn ServerHost,
    level: LevelRef,
    place: &ItemPlace,
    snapshot: Vec<(Pos, FreezeOutcome)>,
) {
    for (npos, outcome) in snapshot {
        if charge_up_to(host, place, FREEZE_COST) == 0 {
            break;
        }
        let state = match outcome {
            FreezeOutcome::Unwaterlog => level.block_state(&*host, npos).and_then(|state| {
                state
                    .with(&host.block_states(), "waterlogged", "false")
                    .ok()
            }),
            FreezeOutcome::PackedIce => host.block_state_id("minecraft:packed_ice"),
            FreezeOutcome::Obsidian => host.block_state_id("minecraft:obsidian"),
            FreezeOutcome::Cobblestone => host.block_state_id("minecraft:cobblestone"),
            FreezeOutcome::None => None,
        };
        if let Some(state) = state {
            let _ = level.set_block(host, npos, state, mod_api::BlockUpdateFlags::CLIENTS);
        }
    }
}

/// `MiningGadget`'s light placement after the mining loop: in dim air
/// past the aimed face (shifted right by half the mining range), the
/// minerslight block goes in when the buffer holds strictly more than its
/// price, charged before the write as upstream drains first.
fn attempt_light_place(
    host: &mut dyn ServerHost,
    level: LevelRef,
    place: &ItemPlace,
    start: Pos,
    face: Pos,
    range: i32,
    facing: Pos,
) {
    let cell = light_cell(start, face, range, facing);
    let Some(block_light) = level.brightness(&*host, mod_api::LightLayer::Block, cell) else {
        return;
    };
    let Some(sky_light) = level.brightness(&*host, mod_api::LightLayer::Sky, cell) else {
        return;
    };
    let cell_air = level.block(&*host, cell).is_some_and(|block| {
        matches!(
            block.id(&*host).as_str(),
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        )
    });
    let Some(cap) = place.capability(host, &mod_api::ITEM_ENERGY) else {
        return;
    };
    let energy = i32::try_from(cap.amount(host)).unwrap_or(0);
    if !light_places(block_light.max(sky_light), cell_air, energy) {
        return;
    }
    if !spend(host, place, LIGHT_COST) {
        return;
    }
    if let Some(state) = host.block_state_id("mininggadgets:minerslight") {
        let _ = level.set_block(host, cell, state, mod_api::BlockUpdateFlags::CLIENTS);
    }
}

/// Give `cost` FE back to the gadget at `place`, when a break it paid for did
/// not happen.
fn refund(host: &mut dyn ServerHost, place: &ItemPlace, cost: i32) {
    if cost <= 0 {
        return;
    }
    if let Some(energy) = place.capability(host, &mod_api::ITEM_ENERGY) {
        let back = u32::try_from(cost).unwrap_or(u32::MAX);
        let _ = host.transaction(|host, tx| Ok::<u32, Infallible>(energy.insert(host, tx, back)));
    }
}

/// Whether the gadget's item cooldown is running for `player`: Horizon's own check, the one the
/// engine makes before an item's use. The block-click route runs before it, so this is where the
/// shot's cooldown is enforced.
fn on_cooldown(host: &mut dyn ServerHost, player: PlayerRef, place: &ItemPlace) -> bool {
    let Some(stack) = place.stack(host) else {
        return false;
    };
    let group = host.item_cooldown_group(&stack);
    player.has_item_cooldown(&*host, &group).unwrap_or(false)
}

/// Puts the gadget's bar back to its charge. The player-authorized break wears the held tool by one a
/// block, and this stack's damage *is* the charge display (the missing share of its capacity), so the
/// wear would show as a drained battery.
fn refresh_bar(host: &mut dyn ServerHost, place: &ItemPlace) {
    let _ = host.transaction(|host, tx| {
        Ok::<bool, Infallible>(place.edit(host, tx, |stack| {
            let data = custom_data_of(stack);
            let energy = energy_of(&data);
            let cap = capacity(&read_upgrades(&data));
            stack.set_damage(bar_damage_for(energy, cap));
        }))
    });
}

// ---------------------------------------------------------------------------
// Who may break what
// ---------------------------------------------------------------------------

/// Whether `player` may break the block at `pos`, as `Player.blockActionRestricted`
/// asked it in 0.1.0: a spectator breaks nothing and an adventure player only
/// what its tool allows.
///
/// The pin exposes no read of an adventure stack's `minecraft:can_break`
/// predicate, so an adventure player's shot is refused rather than guessed —
/// stricter than upstream, and recorded as a gap in `notes.md`.
///
/// These are the refusals a mod can decide **before** energy is spent. The pin has no query for a
/// dedicated server's spawn protection, so the break itself runs through `PlayerRef::destroy_block`
/// (the player-authorized path a vein miner uses), which enforces it per target; a target it refuses
/// costs nothing because the charge is returned.
fn may_break(host: &mut dyn ServerHost, player: PlayerRef, level: LevelRef, pos: Pos) -> bool {
    if matches!(
        player.game_mode(&*host),
        Some(GameMode::Spectator | GameMode::Adventure)
    ) {
        return false;
    }
    // `Player.canUseGameMasterBlocks`: a survival player may not remove a command, structure or
    // jigsaw block, and the actor-free destroy path had no such check.
    let game_master = level
        .block(&*host, pos)
        .is_some_and(|block| is_game_master_block(&block.id(&*host)));
    if game_master && !player.can_use_game_master_blocks(&*host).unwrap_or(false) {
        return false;
    }
    // `WorldBorder.isWithinBounds`: a block outside the border is not a target (`Level.destroyBlock`
    // does not check it either, and a shot may reach past it).
    if let Some([min_x, min_z, max_x, max_z]) = level.world_border(&*host) {
        let x = f64::from(pos[0]) + 0.5;
        let z = f64::from(pos[2]) + 0.5;
        if x <= min_x || x >= max_x || z <= min_z || z >= max_z {
            return false;
        }
    }
    true
}

/// The blocks whose break needs game-master permission: Horizon's own list (the command blocks by
/// `Mode::of_block`, plus the structure, jigsaw and test blocks).
fn is_game_master_block(id: &str) -> bool {
    matches!(
        id,
        "minecraft:command_block"
            | "minecraft:chain_command_block"
            | "minecraft:repeating_command_block"
            | "minecraft:structure_block"
            | "minecraft:jigsaw"
            | "minecraft:test_block"
            | "minecraft:test_instance_block"
    )
}

// ---------------------------------------------------------------------------
// The block a target is, for the pure rules
// ---------------------------------------------------------------------------

/// The block at `pos`, as the pure target rules take it.
fn candidate(host: &mut dyn ServerHost, level: LevelRef, pos: Pos) -> Candidate {
    // A standing ghost is judged as the block it stands for, never as itself
    // (a block entity with no hardness would drop out of the plane).
    if let Some(original) = ghost_original(host, level, pos) {
        return original;
    }
    let Some(state) = level.block_state(&*host, pos) else {
        // Not loaded, out of height: nothing a player could mine.
        return Candidate {
            air: true,
            ..Candidate::default()
        };
    };
    let id = level.block(&*host, pos).map(|block| block.id(&*host));
    // The laser never mines its own light (`MiningCollect.isValid`):
    // a minerslight reads as air here, so it is never a target.
    if id.as_deref() == Some("mininggadgets:minerslight") {
        return Candidate {
            air: true,
            ..Candidate::default()
        };
    }
    let states = host.block_states();
    Candidate {
        air: id.as_deref().is_some_and(|id| {
            matches!(
                id,
                "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
            )
        }),
        fluid: level
            .fluid_state(&*host, pos)
            .is_some_and(|fluid| !fluid.is_empty()),
        waterlogged: level.block_property(&*host, pos, "waterlogged").as_deref() == Some("true"),
        hardness: states.destroy_speed(state).unwrap_or(-1.0),
        block_entity: states.has_block_entity(state).unwrap_or(false),
        // Upstream's `DoorBlock` class test, by id: every door is `<x>_door`.
        door: id.as_deref().is_some_and(|id| id.ends_with("_door")),
    }
}

/// The candidate a standing ghost stands for: the original block's own rules
/// (hardness, water, door), read from the state saved at placement, not from
/// the stand-in. None when no ghost stands there.
fn ghost_original(host: &mut dyn ServerHost, level: LevelRef, pos: Pos) -> Option<Candidate> {
    let holds = level
        .block(&*host, pos)
        .is_some_and(|block| block.id(&*host) == crate::ghost::GHOST_BLOCK);
    if !holds {
        return None;
    }
    let (state, id) = {
        let ghosts = GHOSTS.lock().expect("ghosts are never poisoned");
        let ghost = ghosts.get(&(level, pos))?;
        (ghost.state, ghost.id.clone())
    };
    let states = host.block_states();
    let waterlogged = state.property(&states, "waterlogged").ok().flatten() == Some("true");
    Some(Candidate {
        air: false,
        fluid: waterlogged,
        waterlogged,
        hardness: states.destroy_speed(state).unwrap_or(-1.0),
        block_entity: false,
        door: id.ends_with("_door"),
    })
}

/// A face as the unit vector the pure plane rules take (`BlockFace` is the
/// enum, `Direction`'s normal is what `MiningCollect.collect` reads).
pub(crate) fn face_vector(face: BlockFace) -> Pos {
    match face {
        BlockFace::Down => [0, -1, 0],
        BlockFace::Up => [0, 1, 0],
        BlockFace::North => [0, 0, -1],
        BlockFace::South => [0, 0, 1],
        BlockFace::West => [-1, 0, 0],
        BlockFace::East => [1, 0, 0],
        _ => [0, 1, 0],
    }
}

/// The Haste level (1 for Haste I) `player` carries, 0 when it has none.
fn haste_level(host: &dyn Host, player: PlayerRef) -> i32 {
    effect_level(host, player, "minecraft:haste").unwrap_or(0)
}

/// Whether `player` carries Mining Fatigue.
fn has_fatigue(host: &dyn Host, player: PlayerRef) -> bool {
    effect_level(host, player, "minecraft:mining_fatigue").is_some()
}

/// The level (amplifier + 1) of `effect` on `player`, `None` when absent.
fn effect_level(host: &dyn Host, player: PlayerRef, effect: &str) -> Option<i32> {
    let living = host.living(player.entity())?;
    let effects = living.effects(host)?;
    effects
        .iter()
        .find(|active| active.id.id(host) == effect)
        .map(|active| active.amplifier + 1)
}

// ---------------------------------------------------------------------------
// The laser
// ---------------------------------------------------------------------------

/// One right click of a held gadget: collect the aimed plane, drop what the game
/// will not let this player break, break what the buffer pays for, and start the
/// item's cooldown for the dig time.
///
/// 0.1.0's `native_machine_destroy_block(pos, Some(&tool), false)` is
/// `LevelRef::destroy_block` here, with the acting player's own break rules
/// checked before each block is charged for.
fn fire(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, start: Pos, face: Pos) {
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand,
    };
    let Some(stack) = place.stack(host) else {
        return;
    };
    if !is_gadget(&stack.item().id(&*host)) {
        return;
    }
    // Horizon's own item cooldown: the shot sets it for the dig time, and this route ran before the
    // engine's check, so a second click inside it fired again for free. Checked here, before any
    // energy or block moves, so both routes (the block click and the air ray) obey it.
    if on_cooldown(host, player, &place) {
        return;
    }
    let data = custom_data_of(&stack);
    let upgrades = read_upgrades(&data);
    let range = clamp_range(read_range(&data).min(max_range(&upgrades)));
    let body = player.entity();
    let facing = body
        .head_yaw(&*host)
        .map_or([0, 0, 1], |yaw| facing_from_yaw(f64::from(yaw)));
    let player_y = body.position(&*host).map_or(f64::NAN, |at| at[1]);
    let Some(level) = player.level(&*host) else {
        return;
    };
    let targets: Vec<(Pos, f32)> = collect(start, face, facing, range, SizeMode::Auto, player_y)
        .into_iter()
        .filter_map(|pos| {
            let candidate = candidate(host, level, pos);
            is_valid(&candidate).then_some((pos, candidate.hardness.max(0.0)))
        })
        .collect();
    if targets.is_empty() {
        if light_placer_active(&upgrades) {
            attempt_light_place(host, level, &place, start, face, range, facing);
        }
        return;
    }
    // Every route ends a ghost's countdown here (the held tick, the press pulse
    // and the air ray): put the original block back before anything breaks.
    for (pos, _) in &targets {
        ghost_restore(host, level, *pos);
    }
    let energy = energy_of(&data);
    if energy < reserve(&upgrades, range) {
        return;
    }
    let cost = cost_per_block(&upgrades);
    let paid = affordable(energy, cost, targets.len());
    let mut broken = 0;
    let mut hardness = Vec::with_capacity(paid);
    for (pos, of_block) in targets.iter().take(paid) {
        if !may_break(host, player, level, *pos) {
            continue;
        }
        if !spend(host, &place, cost) {
            break;
        }
        // Freeze reads come before the destroy (see `freeze_snapshot`): a
        // refused target below discards them unpaid.
        let freeze = if freezing_active(&upgrades) {
            freeze_snapshot(host, level, *pos)
        } else {
            Vec::new()
        };
        // The player's own break (`ServerPlayerGameMode.destroyBlock`), as FTB Ultimine breaks a
        // vein: a spectator, an adventure tool, a game-master block without the permission and a
        // dedicated server's spawn protection all leave the block, per target, and the drop is the
        // player's own. The actor-free `Level.destroyBlock` checked none of that.
        let broke = player.destroy_block(host, *pos, false);
        if !broke {
            // A refused target (spawn protection, an unloaded chunk, a parked level) costs
            // nothing: the charge is returned.
            refund(host, &place, cost);
            continue;
        }
        hardness.push(*of_block);
        broken += 1;
        apply_freeze(host, level, &place, freeze);
    }
    if light_placer_active(&upgrades) {
        attempt_light_place(host, level, &place, start, face, range, facing);
    }
    if broken > 0 {
        // The authorized break wears the held tool by one a block; the bar is the charge display, so
        // put it back to what the buffer says.
        refresh_bar(host, &place);
    }
    if broken == 0 {
        return;
    }
    let ticks = break_ticks(
        &hardness,
        range,
        tier(&upgrades, "efficiency_1"),
        haste_level(&*host, player),
        has_fatigue(&*host, player),
    );
    let group = host.item_cooldown_group(&stack);
    let _ = player.set_item_cooldown(host, &group, ticks);
}

/// `Hooks::right_click_block`: a held gadget fires at the aimed face and the
/// click is consumed *before* the block's own use, so a lever or a door in front
/// of the gadget is not also toggled by the shot. The retired bundle cancelled
/// with a success, which is what `cancellation_result` says here.
pub(crate) fn right_click(host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
    let pos = event.click.pos;
    let face = event.click.hit.face;
    let hand = event.click.hand;
    let uuid = event.click.player;
    let (held, is_client) = match host {
        HostSide::Server(host) => {
            let held = event
                .click
                .stack
                .is_some_and(|stack| is_gadget(&stack.item().id(&*host)));
            if held
                && let Some(player) = host.player(uuid)
                && pulse_allowed(host, player)
            {
                // The pulse fired; start the use so held ticks
                // accumulate toward the next block (on_use_tick).
                // Repeat presses while held skip the pulse above.
                fire(host, player, hand, pos, face);
                if let Some(living) = host.living(player.entity()) {
                    let _ = living.start_using_item(&mut *host, hand);
                }
            }
            (held, false)
        }
        HostSide::Client(host) => (
            event
                .click
                .stack
                .is_some_and(|stack| is_gadget(&stack.item().id(host))),
            true,
        ),
    };
    // Client prediction continues so the held use (and with it the
    // beam's in-use gate) starts on this side; the server claim below
    // stays authoritative for the shot itself.
    if !held || is_client {
        return Flow::Continue;
    }
    *event.cancellation_result = InteractionResult::Success;
    Flow::Cancel
}

/// Per-player held-use dig accumulation (centre block, ticks counted),
/// keyed by player UUID. Cleared targets restart the count (see
/// `runtime::dig_step`); stale entries sit harmlessly until the same
/// player uses a gadget again.
type DigState = std::sync::Mutex<std::collections::HashMap<u128, (Option<Pos>, u32)>>;

static DIG_STATE: std::sync::LazyLock<DigState> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Players whose gadget use is currently running (press pulse fired,
/// use started), mapped to the game time of the last press pulse or
/// repeat. A held mouse re-sends block uses at this pin (measured:
/// the obsidian behind the near stone broke inside a 2s hold with no
/// dig fire, run 49619405460), so repeat presses while marked are not
/// pulses — the tick continuation owns firing until release. The mark
/// refreshes on each repeat and release clears it; the 40-tick window
/// is only a backstop if a release is ever missed.
static USING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u128, i64>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

const USING_REPEAT_WINDOW: i64 = 40;

/// How recently a press must have arrived for the held use to still be
/// running: a held mouse re-sends its block use every 4 ticks at this pin
/// (the measured 1,2,3,1 dig trace cycles of runs 49640078327 and
/// 50165478188 under the old 2-tick window), so the window covers one
/// repeat period plus slack.
const USING_FRESH_WINDOW: i64 = 6;

/// One standing renderblock ghost.
struct Ghost {
    /// The original block's exact state, restored when the ghost is taken back.
    state: mod_api::BlockState,
    /// The original block's id, what the client draws.
    id: String,
    /// The original state's canonical text (`/setblock`'s form): what the
    /// client parses back into the exact properties, and what an orphan
    /// regrows from after a reload.
    text: String,
    /// The crack stage last written to the block entity.
    stage: u8,
    /// The server tick counter when the gadget last touched it.
    seen: u64,
    /// The player whose gadget stands over it.
    player: u128,
}

/// The standing ghosts' map: one entry per (level, cell).
type GhostCells = std::sync::Mutex<std::collections::HashMap<(LevelRef, Pos), Ghost>>;

/// The standing ghosts by (level, cell): the server half of the renderblock.
static GHOSTS: std::sync::LazyLock<GhostCells> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// The server tick counter the ghosts age on, bumped by [`sweep_ghosts`].
static SERVER_TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A ghost no gadget touched for this many server ticks regrows (upstream's
/// ten-tick regrow), so a missed release cannot strand a renderblock.
const GHOST_IDLE_TICKS: u64 = 10;

/// Write the ghost's payload (the original block id, its exact state text and
/// the crack stage) into its block entity, which syncs it to the clients that
/// see the cell. The id is kept beside the text so a client from before the
/// text existed still draws something.
fn ghost_write(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    id: &str,
    text: &str,
    stage: u8,
) {
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let mut data = Compound::new();
    data.insert(crate::ghost::NBT_BLOCK.into(), Tag::String(id.into()));
    data.insert(crate::ghost::NBT_STATE.into(), Tag::String(text.into()));
    data.insert(crate::ghost::NBT_STAGE.into(), Tag::Int(i32::from(stage)));
    let _ = entity.merge_data(host, data);
}

/// Keep a ghost standing over `pos` at `stage` for `player`, remembering the
/// original state the first time. Does nothing when the cell already holds a
/// ghost (restaged) or when no block is there.
fn ghost_place(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, stage: u8, player: u128) {
    let now = SERVER_TICKS.load(std::sync::atomic::Ordering::Relaxed);
    enum Action {
        Nothing,
        Restage(u8, String, String),
        Fresh,
    }
    let action = {
        let stands = level
            .block(&*host, pos)
            .is_some_and(|block| block.id(&*host) == crate::ghost::GHOST_BLOCK);
        let mut ghosts = GHOSTS.lock().expect("ghosts are never poisoned");
        if !stands {
            // The cell changed under a remembered ghost (a command, another
            // break): forget it, never restage a block that is no longer ours.
            ghosts.remove(&(level, pos));
        }
        match ghosts.get_mut(&(level, pos)) {
            Some(ghost) => {
                ghost.seen = now;
                ghost.player = player;
                if ghost.stage == stage {
                    Action::Nothing
                } else {
                    ghost.stage = stage;
                    Action::Restage(stage, ghost.id.clone(), ghost.text.clone())
                }
            }
            None => Action::Fresh,
        }
    };
    match action {
        Action::Nothing => {}
        Action::Restage(stage, id, text) => ghost_write(host, level, pos, &id, &text, stage),
        Action::Fresh => {
            let Some(state) = level.block_state(&*host, pos) else {
                return;
            };
            let Some(block) = level.block(&*host, pos) else {
                return;
            };
            let id = block.id(&*host);
            if id == crate::ghost::GHOST_BLOCK {
                return;
            }
            // The exact state as `/setblock` reads it back: the properties
            // survive into the payload, the draw and a reload's regrow. The
            // id alone is the fallback when the host cannot serialize it.
            let text = host.block_state_string(state).unwrap_or_else(|| id.clone());
            let Some(ghost_state) = host.block_state_id(crate::ghost::GHOST_BLOCK) else {
                return;
            };
            GHOSTS.lock().expect("ghosts are never poisoned").insert(
                (level, pos),
                Ghost {
                    state,
                    id: id.clone(),
                    text: text.clone(),
                    stage,
                    seen: now,
                    player,
                },
            );
            let _ = level.set_block(host, pos, ghost_state, mod_api::BlockUpdateFlags::CLIENTS);
            ghost_write(host, level, pos, &id, &text, stage);
        }
    }
}

/// Take the ghost at `pos` back: the original state returns when the cell
/// still holds the ghost. Safe when none stands.
fn ghost_restore(host: &mut dyn ServerHost, level: LevelRef, pos: Pos) {
    let Some(ghost) = GHOSTS
        .lock()
        .expect("ghosts are never poisoned")
        .remove(&(level, pos))
    else {
        return;
    };
    let stands = level
        .block(&*host, pos)
        .is_some_and(|block| block.id(&*host) == crate::ghost::GHOST_BLOCK);
    if stands {
        let _ = level.set_block(host, pos, ghost.state, mod_api::BlockUpdateFlags::CLIENTS);
    }
}

/// Take back every ghost `player`'s gadget stands over (a release).
fn ghost_restore_player(host: &mut dyn ServerHost, player: u128) {
    let cells: Vec<(LevelRef, Pos)> = GHOSTS
        .lock()
        .expect("ghosts are never poisoned")
        .iter()
        .filter(|(_, ghost)| ghost.player == player)
        .map(|(cell, _)| *cell)
        .collect();
    for (level, pos) in cells {
        ghost_restore(host, level, pos);
    }
}

/// The cells `player`'s gadget left ghosts on in `level`: what the held plane
/// diff takes back when the plane moves or the countdown fires.
fn ghosts_of(level: LevelRef, player: u128) -> Vec<Pos> {
    GHOSTS
        .lock()
        .expect("ghosts are never poisoned")
        .iter()
        .filter(|((at, _), ghost)| *at == level && ghost.player == player)
        .map(|((_, pos), _)| *pos)
        .collect()
}

/// Age the ghosts once per server tick and regrow the ones no gadget touched
/// for [`GHOST_IDLE_TICKS`]. Called from the `server_tick` hook.
pub(crate) fn sweep_ghosts(host: &mut dyn ServerHost) {
    let now = SERVER_TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let stale: Vec<(LevelRef, Pos)> = GHOSTS
        .lock()
        .expect("ghosts are never poisoned")
        .iter()
        .filter(|(_, ghost)| now.saturating_sub(ghost.seen) > GHOST_IDLE_TICKS)
        .map(|(cell, _)| *cell)
        .collect();
    for (level, pos) in stale {
        ghost_restore(host, level, pos);
    }
}

/// The ghost block entity's own tick: an orphan (a saved world loaded with a
/// ghost the map does not know) regrows to the block its payload names. Live
/// ghosts age in [`sweep_ghosts`], which knows their level and exact state, so
/// this only fires for leftovers.
pub(crate) fn ghost_tick(
    host: &mut dyn ServerHost,
    pos: Pos,
    entity: &mut mod_api::ModBlockEntityView<'_>,
) {
    let known = GHOSTS
        .lock()
        .expect("ghosts are never poisoned")
        .keys()
        .any(|(_, at)| *at == pos);
    if known {
        return;
    }
    // The payload's exact state text wins; a ghost saved before it existed
    // regrows to its id's default state.
    let state = match entity.nbt.get(&(*crate::ghost::NBT_STATE).into()) {
        Some(Tag::String(text)) => host.block_state_id(&text.to_string_lossy()),
        _ => match entity.nbt.get(&(*crate::ghost::NBT_BLOCK).into()) {
            Some(Tag::String(id)) => host.block_state_id(&id.to_string_lossy()),
            _ => return,
        },
    };
    let Some(state) = state else {
        return;
    };
    let levels: Vec<LevelRef> = host.levels().list_levels();
    for level in levels {
        let holds = level
            .block(&*host, pos)
            .is_some_and(|block| block.id(&*host) == crate::ghost::GHOST_BLOCK);
        if holds {
            let _ = level.set_block(host, pos, state, mod_api::BlockUpdateFlags::CLIENTS);
            return;
        }
    }
}

/// Whether a press pulse should fire (not a held repeat), marking the
/// press time either way.
fn pulse_allowed(host: &mut dyn ServerHost, player: PlayerRef) -> bool {
    let now = player
        .level(&*host)
        .and_then(|level| level.game_time(&*host))
        .unwrap_or(0);
    let mut marks = USING.lock().expect("using marks are never poisoned");
    let repeated = marks
        .get(&player.uuid())
        .is_some_and(|&marked| now - marked < USING_REPEAT_WINDOW);
    marks.insert(player.uuid(), now);
    !repeated
}

/// `ItemPart::release_using` (server only): the held use ended, so the
/// next press is a fresh pulse again.
pub(crate) fn release_using(host: HostSide<'_>, event: &mut mod_api::ReleaseUsingEvent<'_>) {
    let HostSide::Server(host) = host else {
        return;
    };
    let mut player = host.players().acting_player();
    if player.is_none() {
        player = (|| {
            let id = u32::try_from(event.entity?).ok()?;
            let uuid = host.entity(id)?.uuid(&mut *host)?;
            host.player(uuid)
        })();
    }
    if let Some(player) = player {
        let uuid = player.uuid();
        USING
            .lock()
            .expect("using marks are never poisoned")
            .remove(&uuid);
        // The held use ended: its ghost goes back to the original block.
        ghost_restore_player(host, uuid);
    }
}

/// Held-use continuation, driven by `on_use_tick`: a manually
/// started server use never stops at this pin (no stop API; the
/// client never started one to release), so accumulation runs only
/// while repeat presses keep the mark fresh (within 2 ticks — repeats
/// arrive every tick or two during a genuine hold, measured via the
/// dig trace). After release the repeats stop, accumulation halts
/// within 2 ticks (below any countdown), and the stale mark clears
/// the dig state. Fires through the pulse path when the countdown
/// completes.
pub(crate) fn on_use_tick(host: HostSide<'_>, event: &mut mod_api::OnUseTickEvent<'_>) {
    let HostSide::Server(host) = host else {
        return;
    };
    if !is_gadget(&event.stack.item().id(&*host)) {
        return;
    }
    let mut player = host.players().acting_player();
    if player.is_none() {
        player = (|| {
            let id = u32::try_from(event.entity?).ok()?;
            let uuid = host.entity(id)?.uuid(&mut *host)?;
            host.player(uuid)
        })();
    }
    let Some(player) = player else {
        return;
    };
    let uuid = player.uuid();
    let now = player
        .level(&*host)
        .and_then(|level| level.game_time(&*host))
        .unwrap_or(0);
    let fresh = USING
        .lock()
        .expect("using marks are never poisoned")
        .get(&uuid)
        .is_some_and(|&marked| now - marked <= USING_FRESH_WINDOW);
    if !fresh {
        {
            let mut state = DIG_STATE.lock().expect("dig state is never poisoned");
            if let Some(entry) = state.get_mut(&uuid) {
                *entry = (None, 0);
            }
        }
        // No running use: any ghost this player left goes back.
        ghost_restore_player(host, uuid);
        return;
    }
    let mut hand_is_gadget = |hand: Hand| {
        ItemPlace::PlayerHand { player: uuid, hand }
            .stack(&mut *host)
            .is_some_and(|stack| is_gadget(&stack.item().id(&*host)))
    };
    let hand = if hand_is_gadget(Hand::Main) {
        Some(Hand::Main)
    } else if hand_is_gadget(Hand::Off) {
        Some(Hand::Off)
    } else {
        None
    };
    let Some(hand) = hand else {
        return;
    };
    dig_tick(host, player, hand, event.stack);
}

/// One held tick for one player: accumulate toward the aimed block's
/// countdown and fire through the pulse path when it completes.
fn dig_tick(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: &ItemStack) {
    let uuid = player.uuid();
    let hit = player
        .entity()
        .pick(&*host, f64::from(MIN_BEAM_RANGE))
        .filter(|hit| !hit.miss);
    let (target, need, plane) = match &hit {
        Some(hit) => {
            let face = face_vector(hit.face);
            let data = custom_data_of(stack);
            let upgrades = read_upgrades(&data);
            let range = clamp_range(read_range(&data).min(max_range(&upgrades)));
            let body = player.entity();
            let facing = facing_from_yaw(f64::from(body.head_yaw(&*host).unwrap_or(0.0)));
            let player_y = body.position(&*host).map_or(f64::NAN, |at| at[1]);
            let Some(level) = player.level(&*host) else {
                return;
            };
            // Every legal cell of the plane: the countdown's hardness average
            // and the cells the ghost stands over are the same set.
            let cells: Vec<(Pos, f32)> =
                collect(hit.block, face, facing, range, SizeMode::Auto, player_y)
                    .into_iter()
                    .filter_map(|pos| {
                        let candidate = candidate(host, level, pos);
                        is_valid(&candidate).then_some((pos, candidate.hardness.max(0.0)))
                    })
                    .collect();
            if cells.is_empty() {
                (None, 0, Vec::new())
            } else {
                let hardness: Vec<f32> = cells.iter().map(|(_, of_block)| *of_block).collect();
                let plane: Vec<Pos> = cells.iter().map(|(pos, _)| *pos).collect();
                (
                    Some(hit.block),
                    break_ticks(
                        &hardness,
                        range,
                        tier(&upgrades, "efficiency_1"),
                        haste_level(&*host, player),
                        has_fatigue(&*host, player),
                    ),
                    plane,
                )
            }
        }
        None => (None, 0, Vec::new()),
    };
    let (next_target, next_ticks, fire_now) = {
        let mut state = DIG_STATE.lock().expect("dig state is never poisoned");
        let entry = state.entry(uuid).or_insert((None, 0));
        let (next_target, next_ticks, fire_now) =
            crate::runtime::dig_step(entry.0, entry.1, target, need);
        *entry = (next_target, next_ticks);
        (next_target, next_ticks, fire_now)
    };
    if std::env::var_os("MG_BEAM_TRACE").is_some() {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/opencode/mg-beam-trace.log")
        {
            let _ = writeln!(
                file,
                "[mg-dig] target={next_target:?} need={need} -> ticks={next_ticks} fire={fire_now}",
            );
        }
    }
    // The renderblock follows the countdown cell by cell: every standing ghost
    // the plane no longer holds is taken back (the aim moved, or the countdown
    // fired), and the whole plane is restaged while it counts. Upstream ghosts
    // every target; the plane is the set the pulse would break.
    if let Some(level) = player.level(&*host) {
        let standing = ghosts_of(level, uuid);
        let keep: &[Pos] = if fire_now { &[] } else { &plane };
        for pos in crate::runtime::ghosts_to_restore(&standing, keep) {
            ghost_restore(host, level, pos);
        }
        if !fire_now && crate::runtime::ghost_shown(next_ticks, need) {
            let stage = crate::runtime::ghost_stage(next_ticks, need);
            for pos in &plane {
                ghost_place(host, level, *pos, stage, uuid);
            }
        }
    }
    if fire_now && let Some(hit) = hit {
        fire(host, player, hand, hit.block, face_vector(hit.face));
    }
}

/// `ItemPart::use_item`: a right click in the air ray-casts to the beam range and
/// fires at the face the ray met. The click is claimed (the item's own use never
/// runs), as the retired `use_item` hook's `claimed` was.
pub(crate) fn use_in_air(
    host: HostSide<'_>,
    event: &mut UseItemEvent<'_>,
) -> Option<InteractionResult> {
    if let HostSide::Server(host) = host
        && let Some(player) = host.player(event.player)
        && let Some(hit) = player.entity().pick(&*host, f64::from(MIN_BEAM_RANGE))
        && !hit.miss
        && pulse_allowed(host, player)
    {
        fire(host, player, event.hand, hit.block, face_vector(hit.face));
        if let Some(living) = host.living(player.entity()) {
            let _ = living.start_using_item(&mut *host, event.hand);
        }
    }
    Some(InteractionResult::Success)
}

/// The gadget's tooltip: its charge, its per-block price and its range.
pub(crate) fn tooltip(_host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
    let data = custom_data_of(event.stack);
    let upgrades = read_upgrades(&data);
    let energy = energy_of(&data);
    let range = clamp_range(read_range(&data).min(max_range(&upgrades)));
    event.lines.push((
        Text::translate(
            "mininggadgets.gadget.energy",
            vec![
                Text::literal(energy.to_string()),
                Text::literal(capacity(&upgrades).to_string()),
            ],
        ),
        0xFF55FF55,
    ));
    event.lines.push((
        Text::translate(
            "mininggadgets.tooltip.item.break_cost",
            vec![Text::literal(cost_per_block(&upgrades).to_string())],
        ),
        0xFFFF5555,
    ));
    event.lines.push((
        Text::translate(
            "mininggadgets.gadget.range_change",
            vec![Text::literal(range.to_string())],
        ),
        0xFFAAAAAA,
    ));
}

// ---------------------------------------------------------------------------
// The commands
// ---------------------------------------------------------------------------

/// The acting player's main-hand gadget, `None` when the player holds anything
/// else (or is not a player at all).
fn held_gadget(host: &mut dyn ServerHost, player: PlayerRef) -> Option<ItemStack> {
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand: Hand::Main,
    };
    let stack = place.stack(host)?;
    is_gadget(&stack.item().id(&*host)).then_some(stack)
}

/// `/mininggadgets info`: the report line, or `None` when the player holds no
/// gadget.
pub(crate) fn info_line(host: &mut dyn ServerHost, player: PlayerRef) -> Option<String> {
    let stack = held_gadget(host, player)?;
    let time = player
        .level(&*host)
        .and_then(|level| level.game_time(&*host))
        .unwrap_or(0);
    Some(Sight::of(&stack, time).line())
}

/// `/mininggadgets energy <amount>`: charge or drain the held gadget to `amount`
/// FE (clamped to its battery tier's capacity), answering what it now holds
/// and that capacity.
pub(crate) fn set_energy(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    target: i32,
) -> Option<(i32, i32)> {
    let stack = held_gadget(host, player)?;
    let cap = capacity(&read_upgrades(&custom_data_of(&stack)));
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand: Hand::Main,
    };
    let energy = place.capability(host, &mod_api::ITEM_ENERGY)?;
    let held = i32::try_from(energy.amount(host)).unwrap_or(i32::MAX);
    let target = target.clamp(0, cap);
    if target > held {
        let offer = u32::try_from(target - held).unwrap_or(u32::MAX);
        let _ = host.transaction(|host, tx| Ok::<u32, Infallible>(energy.insert(host, tx, offer)));
    } else if target < held {
        let want = u32::try_from(held - target).unwrap_or(u32::MAX);
        let _ = host.transaction(|host, tx| Ok::<u32, Infallible>(energy.extract(host, tx, want)));
    }
    Some((i32::try_from(energy.amount(host)).unwrap_or(0), cap))
}

/// `/mininggadgets range <size>`: set the held gadget's mining range, never past
/// what its size upgrades allow. Answers the range it stored and the maximum.
pub(crate) fn set_range(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    size: i32,
) -> Option<(i32, i32)> {
    let stack = held_gadget(host, player)?;
    let allowed = max_range(&read_upgrades(&custom_data_of(&stack)));
    let range = clamp_range(size).min(allowed);
    edit_held(host, player, |data| write_range(data, range));
    Some((range, allowed))
}

/// `/mininggadgets upgrade <name>`: add an upgrade to the held gadget, or clear
/// the whole list with `clear`. Refuses a duplicate and a name the mod does not
/// know. Answers the summary, the new price and the range.
pub(crate) fn add_upgrade(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    name: &str,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let data = custom_data_of(&stack);
    let mut upgrades = read_upgrades(&data);
    let before = energy_of(&data);
    let energy = if name == "clear" {
        upgrades.clear();
        energy_after_extract(&upgrades, before)
    } else {
        // The table's insert rules (duplicate/unknown, silk/fortune cancel):
        // this harness command writes the same list the table would.
        upgrades =
            crate::runtime::apply_insert(&upgrades, name).map_err(|refusal| match refusal {
                crate::runtime::InsertRefusal::Duplicate => {
                    format!("The gadget already has {name}.")
                }
                crate::runtime::InsertRefusal::Unknown => format!("{name} is not an upgrade."),
            })?;
        energy_after_insert(name, &upgrades, before)
    };
    // The chosen range never exceeds what the new size allows.
    let range = clamp_range(read_range(&data).min(max_range(&upgrades)));
    edit_held(host, player, |data| {
        write_upgrades(data, &upgrades);
        write_range(data, range);
        apply_energy(data, energy);
    });
    Ok(format!(
        "Mining Gadget upgrades: {}, per block {}, range {range} of {}.",
        upgrades_summary(&upgrades),
        cost_per_block(&upgrades),
        max_range(&upgrades)
    ))
}

/// Consume one `card_id` stack from the player's inventory (the table
/// insert's card), shrinking or clearing its slot. False when uncarried.
fn consume_card(host: &mut dyn ServerHost, player: PlayerRef, card_id: &str) -> bool {
    let Some(slots) = player.inventory_slots(&*host) else {
        return false;
    };
    for (slot, stack) in slots {
        if stack.item().id(&*host) != card_id {
            continue;
        }
        let rest = if stack.count() <= 1 {
            None
        } else {
            let mut smaller = stack;
            if smaller.set_count(smaller.count() - 1).is_err() {
                return false;
            }
            Some(smaller)
        };
        return player.set_inventory_slot(host, slot, rest).is_ok();
    }
    false
}

/// `/mininggadgets table insert <name>`: the Modification Table insert
/// route — consume the named upgrade card from the player's inventory and
/// install it on the held gadget under the table's insert rules.
pub(crate) fn table_insert(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    name: &str,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let data = custom_data_of(&stack);
    let upgrades = read_upgrades(&data);
    let next = crate::runtime::apply_insert(&upgrades, name).map_err(|refusal| match refusal {
        crate::runtime::InsertRefusal::Duplicate => format!("The gadget already has {name}."),
        crate::runtime::InsertRefusal::Unknown => format!("{name} is not an upgrade."),
    })?;
    let card_id = format!("mininggadgets:upgrade_{name}");
    if !consume_card(host, player, &card_id) {
        return Err(format!("You are not carrying upgrade_{name}."));
    }
    let range = clamp_range(read_range(&data).min(max_range(&next)));
    let energy = energy_after_insert(name, &next, energy_of(&data));
    edit_held(host, player, |data| {
        write_upgrades(data, &next);
        write_range(data, range);
        apply_energy(data, energy);
    });
    Ok(format!(
        "Modification Table: installed {name} from your inventory."
    ))
}

/// `/mininggadgets table extract <name>`: the table extract route — remove
/// the named upgrade from the held gadget and give its card back (thrown
/// at the player's feet when the inventory cannot take it, as upstream's
/// add-or-drop does).
pub(crate) fn table_extract(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    name: &str,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let data = custom_data_of(&stack);
    let upgrades = read_upgrades(&data);
    let next = crate::runtime::apply_extract(&upgrades, name)
        .map_err(|_| format!("The gadget does not have {name}."))?;
    let range = clamp_range(read_range(&data).min(max_range(&next)));
    let energy = energy_after_extract(&next, energy_of(&data));
    edit_held(host, player, |data| {
        write_upgrades(data, &next);
        write_range(data, range);
        apply_energy(data, energy);
    });
    let card_id = format!("mininggadgets:upgrade_{name}");
    if let Some(key) = resolve_item_key(host, &card_id) {
        let _ = player.give_stack(host, mod_api::ItemStack::of(key));
    }
    Ok(format!(
        "Modification Table: extracted {name} to your inventory."
    ))
}

/// The filter mode's word for command replies.
fn filter_mode(data: &Compound) -> &'static str {
    if read_whitelist(data) {
        "whitelist"
    } else {
        "blacklist"
    }
}

/// `/mininggadgets filter add <item>`: resolve the item once (caching its
/// key for the level host's matcher) and append it to the held gadget's
/// filter list. Refuses an unknown item and a duplicate.
pub(crate) fn filter_add(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    item: &str,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    if !resolve_filter_id(host, item) {
        return Err(format!("{item} is not an item."));
    }
    let data = custom_data_of(&stack);
    let mut filters = read_filters(&data);
    if filters.iter().any(|f| f == item) {
        return Err(format!("The gadget already filters {item}."));
    }
    filters.push(item.to_owned());
    let mode = filter_mode(&data);
    let count = filters.len();
    edit_held(host, player, |data| write_filters(data, &filters));
    Ok(format!(
        "Mining Gadget filter added {item} ({count} filters, {mode})."
    ))
}

/// `/mininggadgets filter remove <item>`: drop one entry from the held
/// gadget's filter list; refuses an entry it does not hold.
pub(crate) fn filter_remove(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    item: &str,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let data = custom_data_of(&stack);
    let mut filters = read_filters(&data);
    if !filters.iter().any(|f| f == item) {
        return Err(format!("The gadget does not filter {item}."));
    }
    filters.retain(|f| f != item);
    let mode = filter_mode(&data);
    let count = filters.len();
    edit_held(host, player, |data| write_filters(data, &filters));
    Ok(format!(
        "Mining Gadget filter removed {item} ({count} filters, {mode})."
    ))
}

/// `/mininggadgets filter clear`: empty the held gadget's filter list (the
/// mode stays as it was, as upstream's component does).
pub(crate) fn filter_clear(host: &mut dyn ServerHost, player: PlayerRef) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let mode = filter_mode(&custom_data_of(&stack));
    edit_held(host, player, |data| write_filters(data, &[]));
    Ok(format!(
        "Mining Gadget filters cleared (0 filters, {mode})."
    ))
}

/// `/mininggadgets filter list`: the held gadget's filter readback.
pub(crate) fn filter_list(host: &mut dyn ServerHost, player: PlayerRef) -> Option<String> {
    let stack = held_gadget(host, player)?;
    let data = custom_data_of(&stack);
    let filters = read_filters(&data);
    let listed = if filters.is_empty() {
        "empty".to_owned()
    } else {
        filters.join(", ")
    };
    Some(format!(
        "Mining Gadget filters: {listed}, mode {}.",
        filter_mode(&data)
    ))
}

/// `/mininggadgets filter whitelist`: toggle the held gadget's filter mode.
/// Upstream's screen toggle writes the same boolean.
pub(crate) fn filter_toggle_whitelist(
    host: &mut dyn ServerHost,
    player: PlayerRef,
) -> Result<String, String> {
    let stack =
        held_gadget(host, player).ok_or_else(|| "Hold a Mining Gadget first.".to_owned())?;
    let data = custom_data_of(&stack);
    let next = !read_whitelist(&data);
    let count = read_filters(&data).len();
    edit_held(host, player, |data| write_whitelist(data, next));
    let mode = if next { "whitelist" } else { "blacklist" };
    Ok(format!(
        "Mining Gadget filter mode: {mode} ({count} filters)."
    ))
}

/// Change the held gadget's component data in one transaction.
fn edit_held(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    change: impl FnOnce(&mut Compound),
) -> bool {
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand: Hand::Main,
    };
    host.transaction(|host, tx| {
        Ok::<bool, Infallible>(place.edit(host, tx, |stack| edit_data(stack, change)))
    })
    .unwrap_or(false)
}

/// One laser break whose drops a magnet routed away from the ground: the
/// firing player's stacks and experience, held until the next server tick
/// gives them (the `block_drops` hook runs inside a level write, which
/// writes nothing).
pub(crate) struct PendingMagnet {
    player: u128,
    dimension: String,
    at: [f64; 3],
    stacks: Vec<ItemStack>,
    experience: u32,
}

/// The magnet queue between `block_drops` and the next `server_tick`.
#[derive(Default)]
pub(crate) struct MagnetQueue {
    pending: Vec<PendingMagnet>,
}

impl MagnetQueue {
    fn push(&mut self, entry: PendingMagnet) {
        self.pending.push(entry);
    }

    fn take_all(&mut self) -> Vec<PendingMagnet> {
        std::mem::take(&mut self.pending)
    }
}

/// The magnet queue between `block_drops` and the next `server_tick`.
static PENDING_MAGNET: std::sync::LazyLock<std::sync::Mutex<MagnetQueue>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(MagnetQueue::default()));

/// The gadget items' registration keys, remembered at `register` so
/// `block_drops` can tell a gadget tool from any other stack: the hook's
/// `LevelHost` answers no item-id reads.
static GADGET_KEYS: std::sync::OnceLock<Vec<mod_api::ItemKey>> = std::sync::OnceLock::new();

/// Remember the gadget keys `Registrar::item_key` issued.
pub(crate) fn remember_gadget_keys(keys: Vec<mod_api::ItemKey>) {
    let _ = GADGET_KEYS.set(keys);
}

/// Filter item ids resolved to their process-local keys this session.
/// Resolution needs a `Host` (`ItemsHost::item_key`), which the
/// `block_drops` hook's level host is not; the filter commands resolve on
/// add, and unresolved saved filters are noted in `FILTER_WANTED` for the
/// next server tick to resolve (until then they match nothing).
static FILTER_KEYS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, mod_api::ItemKey>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Filter ids seen at a break before they were resolved.
static FILTER_WANTED: std::sync::LazyLock<std::sync::Mutex<Vec<String>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(Vec::new()));

/// Resolve a filter item id to its key through the server host, caching it
/// for the level host's later reads. False when the id names no item.
/// Resolve an item id to its key through the server host, caching it for
/// later host-free reads (`Filter` matcher and table card gives).
pub(crate) fn resolve_item_key(host: &mut dyn ServerHost, id: &str) -> Option<mod_api::ItemKey> {
    if let Some(key) = FILTER_KEYS
        .lock()
        .expect("the filter key cache is never poisoned")
        .get(id)
    {
        return Some(*key);
    }
    let identifier = mod_api::Identifier::parse(id).ok()?;
    let key = host.item_key(&identifier)?;
    FILTER_KEYS
        .lock()
        .expect("the filter key cache is never poisoned")
        .insert(id.to_owned(), key);
    Some(key)
}

pub(crate) fn resolve_filter_id(host: &mut dyn ServerHost, id: &str) -> bool {
    resolve_item_key(host, id).is_some()
}

/// `Hooks::block_drops` for a laser break. Void is the outer gate: with
/// void installed and the filter matcher disallowing the block, its drops
/// and experience are deleted (nothing queues, nothing spawns). An allowed
/// magnet break takes its drops (and experience) off the ground list into
/// the queue the next server tick gives the firing player. Anything else —
/// another mod's break, a hand break, a gadget with neither upgrade on —
/// keeps vanilla's drops exactly as built.
pub(crate) fn on_block_drops(event: &mut mod_api::BlockDropsEvent<'_>) {
    let (Some(breaker), Some(tool)) = (event.breaker, event.tool) else {
        return;
    };
    let Some(keys) = GADGET_KEYS.get() else {
        return;
    };
    if !keys.contains(&tool.item()) {
        return;
    }
    let data = custom_data_of(tool);
    let upgrades = read_upgrades(&data);
    let void_active = crate::runtime::active(&upgrades, "void_junk");
    let magnet = crate::runtime::magnet_active(&upgrades);
    if !void_active && !magnet {
        return;
    }
    let allowed = if void_active {
        let filters = read_filters(&data);
        let cache = FILTER_KEYS
            .lock()
            .expect("the filter key cache is never poisoned");
        let mut resolved: Vec<Option<mod_api::ItemKey>> = Vec::with_capacity(filters.len());
        let mut wanted: Vec<String> = Vec::new();
        for id in &filters {
            match cache.get(id) {
                Some(key) => resolved.push(Some(*key)),
                None => {
                    resolved.push(None);
                    wanted.push(id.clone());
                }
            }
        }
        drop(cache);
        if !wanted.is_empty() {
            FILTER_WANTED
                .lock()
                .expect("the filter wanted list is never poisoned")
                .extend(wanted);
        }
        let drop_matches: Vec<bool> = event
            .drops
            .iter()
            .map(|drop| {
                resolved.iter().flatten().any(|key| {
                    let filter = ItemStack::of(*key);
                    drop.stack.same_item(&filter) && drop.stack.same_components(&filter)
                })
            })
            .collect();
        crate::runtime::block_allowed(read_whitelist(&data), filters.len(), &drop_matches)
    } else {
        true
    };
    match crate::runtime::drop_route(void_active, magnet, allowed) {
        crate::runtime::DropRoute::Ground => return,
        crate::runtime::DropRoute::Void => {
            event.drops.clear();
            event.experience = 0;
            return;
        }
        crate::runtime::DropRoute::Magnet => {}
    }
    let drops = std::mem::take(&mut *event.drops);
    let stacks: Vec<ItemStack> = drops
        .into_iter()
        .filter(|drop| drop.stack.count() > 0)
        .map(|drop| drop.stack)
        .collect();
    let experience = event.experience;
    event.experience = 0;
    if stacks.is_empty() && experience == 0 {
        return;
    }
    let at = [
        f64::from(event.pos.x),
        f64::from(event.pos.y),
        f64::from(event.pos.z),
    ];
    PENDING_MAGNET
        .lock()
        .expect("the magnet queue is never poisoned")
        .push(PendingMagnet {
            player: breaker,
            dimension: event.dimension.key().id().to_owned(),
            at,
            stacks,
            experience,
        });
}

/// `Hooks::server_tick`: give each routed break's stacks to its firing
/// player. `give_stack` is `/give` semantics in the engine — matching
/// stacks fill, then empty slots, and what does not fit is thrown at the
/// player's feet, which is upstream's `addItem` false → `popResource`
/// remainder. A player who has left gets the stacks back on the ground
/// where their break happened.
pub(crate) fn drain_magnet(host: &mut dyn ServerHost) {
    // Resolve any filter ids a break met before they were cached (saved
    // gadgets after a load), so the next break matches against them.
    let wanted = std::mem::take(
        &mut *FILTER_WANTED
            .lock()
            .expect("the filter wanted list is never poisoned"),
    );
    for id in &wanted {
        resolve_filter_id(&mut *host, id);
    }
    let pending = {
        let mut queue = PENDING_MAGNET
            .lock()
            .expect("the magnet queue is never poisoned");
        queue.take_all()
    };
    if pending.is_empty() {
        return;
    }
    let _ = host.transaction(|host, _tx| {
        for entry in pending {
            match host.player(entry.player) {
                Some(player) => {
                    for stack in entry.stacks {
                        let _ = player.give_stack(&mut *host, stack);
                    }
                    if entry.experience > 0 {
                        let _ = player.give_experience_points(&mut *host, entry.experience);
                    }
                }
                None => {
                    if let Some(level) = host.level(&entry.dimension) {
                        for stack in entry.stacks {
                            let _ = level.spawn_item(
                                &mut *host,
                                entry.at[0],
                                entry.at[1],
                                entry.at[2],
                                stack,
                                10,
                            );
                        }
                    }
                }
            }
        }
        Ok::<(), Infallible>(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{BASE_COST, MAX_ENERGY, cost_per_block};

    fn upgrades(names: &[&str]) -> Vec<UpgradeEntry> {
        names.iter().map(|name| UpgradeEntry::new(name)).collect()
    }

    /// A key of a compound. `Compound` is a `BTreeMap<JavaString, Tag>` and the
    /// key type is not exported, so every read goes through `Into` (trap 13).
    fn at<'a>(data: &'a Compound, key: &str) -> Option<&'a Tag> {
        data.get(&key.into())
    }

    fn energy_data() -> Compound {
        // A gadget that already carries its 0.1.0 keys.
        let mut data = Compound::new();
        write_upgrades(&mut data, &upgrades(&["silk", "range_2"]));
        write_range(&mut data, 3);
        apply_energy(&mut data, 9_800);
        data
    }

    #[test]
    fn only_the_jars_three_gadgets_are_gadgets() {
        for id in GADGETS {
            assert!(is_gadget(id), "{id} is a gadget");
        }
        assert!(!is_gadget("mininggadgets:upgrade_silk"));
        assert!(!is_gadget("minecraft:stick"));
    }

    #[test]
    fn the_upgrades_round_trip_through_the_component_0_1_0_wrote() {
        let mut data = Compound::new();
        let list = vec![
            UpgradeEntry::new("silk"),
            UpgradeEntry {
                name: "fortune_1".to_owned(),
                active: false,
            },
        ];
        write_upgrades(&mut data, &list);
        assert_eq!(read_upgrades(&data), list);
        // The 0.1.0 shape, so a gadget made before the migration keeps its list.
        let Some(Tag::List(entries)) = at(&data, UPGRADES) else {
            panic!("the upgrade list is a list under `{UPGRADES}`");
        };
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].get(NAME),
            Some(&Tag::String("silk".into())),
            "each entry is a compound with `name`"
        );
        assert_eq!(
            entries[0].get(ACTIVE),
            Some(&Tag::Byte(1)),
            "and `active` as a byte"
        );
        assert_eq!(entries[1].get(ACTIVE), Some(&Tag::Byte(0)));
    }

    #[test]
    fn an_empty_upgrade_list_writes_no_key() {
        let mut data = energy_data();
        write_upgrades(&mut data, &[]);
        assert!(
            at(&data, UPGRADES).is_none(),
            "an empty list is removed, not written empty"
        );
        assert_eq!(read_upgrades(&data), Vec::new());
    }

    #[test]
    fn the_range_is_one_until_it_is_written_and_one_removes_it() {
        let mut data = Compound::new();
        assert_eq!(read_range(&data), 1, "1 is the default");
        write_range(&mut data, 5);
        assert_eq!(read_range(&data), 5);
        assert_eq!(at(&data, RANGE), Some(&Tag::Int(5)));
        write_range(&mut data, 1);
        assert!(
            at(&data, RANGE).is_none(),
            "the default is stored as no key at all"
        );
        assert_eq!(read_range(&data), 1);
    }

    #[test]
    fn the_charge_is_the_zero_point_one_key_and_zero_removes_it() {
        let mut data = Compound::new();
        assert_eq!(energy_of(&data), 0, "an uncharged gadget reads empty");
        apply_energy(&mut data, 9_800);
        assert_eq!(energy_of(&data), 9_800);
        assert_eq!(
            at(&data, ENERGY),
            Some(&Tag::Int(9_800)),
            "the retired bundle's `minecraft:custom_data.horizon_energy` int"
        );
        apply_energy(&mut data, 0);
        assert!(
            at(&data, ENERGY).is_none(),
            "a flat gadget carries nothing, so it is the data of a new one"
        );
    }

    #[test]
    fn the_charge_is_clamped_to_the_buffer() {
        let mut data = Compound::new();
        apply_energy(&mut data, MAX_ENERGY + 5_000);
        assert_eq!(energy_of(&data), MAX_ENERGY);
        apply_energy(&mut data, -5_000);
        assert_eq!(energy_of(&data), 0, "a negative charge is no charge");
    }

    #[test]
    fn a_battery_upgrade_raises_the_clamp_and_the_info_denominator() {
        let mut data = Compound::new();
        write_upgrades(&mut data, &upgrades(&["battery_1"]));
        apply_energy(&mut data, 1_500_000);
        assert_eq!(energy_of(&data), 1_500_000, "above the base buffer");
        apply_energy(&mut data, 2_500_000);
        assert_eq!(
            energy_of(&data),
            2_000_000,
            "clamped at the tier-1 capacity"
        );
        let sight = Sight::of_data(&data, 42);
        assert_eq!(
            sight.line(),
            "Mining Gadget: 2000000/2000000 FE, per block 200, range 1 of 1, \
             upgrades battery_1, t=42"
        );
    }

    #[test]
    fn the_filters_round_trip_through_the_component() {
        let mut data = Compound::new();
        assert!(read_filters(&data).is_empty());
        write_filters(
            &mut data,
            &[
                "minecraft:cobblestone".to_owned(),
                "minecraft:dirt".to_owned(),
            ],
        );
        assert_eq!(
            read_filters(&data),
            ["minecraft:cobblestone", "minecraft:dirt"]
        );
        write_filters(&mut data, &[]);
        assert!(read_filters(&data).is_empty());
        assert!(
            at(&data, FILTERS).is_none(),
            "an empty filter list is stored as no key"
        );
    }

    #[test]
    fn the_filter_mode_defaults_to_whitelist() {
        let mut data = Compound::new();
        assert!(read_whitelist(&data), "upstream getWhiteList defaults true");
        write_whitelist(&mut data, false);
        assert!(!read_whitelist(&data));
        write_whitelist(&mut data, true);
        assert!(read_whitelist(&data));
    }

    #[test]
    fn charging_keeps_the_upgrades_and_the_range_beside_it() {
        // The three keys share one `minecraft:custom_data` compound: writing the
        // charge must not drop its siblings (the retired bundle's bug class).
        let mut data = energy_data();
        apply_energy(&mut data, 8_200);
        assert_eq!(read_upgrades(&data), upgrades(&["silk", "range_2"]));
        assert_eq!(read_range(&data), 3);
        assert_eq!(energy_of(&data), 8_200);
        assert_eq!(
            data.len(),
            3,
            "exactly the three keys the port keeps, nothing else"
        );
    }

    #[test]
    fn the_magnet_queue_drains_once_in_order() {
        let mut queue = MagnetQueue::default();
        assert!(queue.take_all().is_empty(), "an empty queue drains empty");
        queue.push(PendingMagnet {
            player: 1,
            dimension: "minecraft:the_end".to_owned(),
            at: [0.0, 0.0, 0.0],
            stacks: Vec::new(),
            experience: 5,
        });
        queue.push(PendingMagnet {
            player: 2,
            dimension: "minecraft:the_end".to_owned(),
            at: [1.0, 2.0, 3.0],
            stacks: Vec::new(),
            experience: 7,
        });
        let drained = queue.take_all();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].player, 1);
        assert_eq!(drained[0].experience, 5);
        assert_eq!(drained[1].player, 2);
        assert_eq!(drained[1].experience, 7);
        assert!(
            queue.take_all().is_empty(),
            "a second drain gives nothing again (no double-give)"
        );
    }

    #[test]
    fn the_game_master_blocks_are_the_ones_horizon_guards() {
        // The list Horizon's own `is_game_master_block` uses: breaking one needs the permission a
        // survival player does not have, and the actor-free destroy path never asked.
        for id in [
            "minecraft:command_block",
            "minecraft:chain_command_block",
            "minecraft:repeating_command_block",
            "minecraft:structure_block",
            "minecraft:jigsaw",
            "minecraft:test_block",
            "minecraft:test_instance_block",
        ] {
            assert!(
                is_game_master_block(id),
                "{id} needs game-master permission"
            );
        }
        for id in ["minecraft:stone", "minecraft:obsidian", "minecraft:barrel"] {
            assert!(!is_game_master_block(id), "{id} is an ordinary block");
        }
    }

    #[test]
    fn the_summary_names_an_inactive_upgrade() {
        assert_eq!(upgrades_summary(&[]), "empty");
        assert_eq!(upgrades_summary(&upgrades(&["silk"])), "silk");
        assert_eq!(
            upgrades_summary(&upgrades(&["silk", "fortune_1", "size_2"])),
            "silk, fortune_1, size_2"
        );
        let mixed = vec![
            UpgradeEntry::new("silk"),
            UpgradeEntry {
                name: "fortune_1".to_owned(),
                active: false,
            },
        ];
        assert_eq!(upgrades_summary(&mixed), "silk, fortune_1 (off)");
    }

    #[test]
    fn the_info_line_is_the_one_the_e2e_asserts() {
        let sight = Sight {
            energy: 10_000,
            cost: cost_per_block(&[]),
            range: 1,
            max_range: 1,
            upgrades: Vec::new(),
            time: 168,
        };
        assert_eq!(
            sight.line(),
            "Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1, upgrades empty, t=168"
        );
        assert_eq!(sight.cost, BASE_COST, "the base price of one block");
        let upgraded = Sight {
            energy: 8_200,
            cost: cost_per_block(&upgrades(&["silk", "fortune_2"])),
            range: 3,
            max_range: 3,
            upgrades: upgrades(&["silk", "fortune_2", "size_1"]),
            time: 1032,
        };
        assert_eq!(
            upgraded.line(),
            "Mining Gadget: 8200/1000000 FE, per block 360, range 3 of 3, upgrades silk, \
             fortune_2, size_1, t=1032"
        );
        assert_eq!(
            tier(&upgrades(&["fortune_2"]), "fortune_1"),
            2,
            "the tier the summary prints is the runtime's"
        );
        assert!(crate::runtime::active(&upgrades(&["silk"]), "silk"));
    }

    #[test]
    fn a_gadgets_sight_is_read_from_its_own_component_data() {
        // The readout `/mininggadgets info` prints comes from the same three keys
        // the codec writes; the harness reads the line, not the stack.
        let data = energy_data();
        let sight = Sight::of_data(&data, 527);
        // The plane is the *size* upgrade's, so a range upgrade alone (the stored
        // range is 3) still mines one block, and silk adds its 100 FE a block.
        assert_eq!(
            sight.line(),
            "Mining Gadget: 9800/1000000 FE, per block 300, range 1 of 1, upgrades silk, range_2, \
             t=527"
        );
        let mut sized = energy_data();
        write_upgrades(&mut sized, &upgrades(&["silk", "range_2", "size_2"]));
        let sight = Sight::of_data(&sized, 1032);
        assert_eq!(
            sight.line(),
            "Mining Gadget: 9800/1000000 FE, per block 300, range 3 of 5, upgrades silk, range_2, \
             size_2, t=1032"
        );
        assert_eq!(sight.energy, energy_of(&sized));
        assert_eq!(sight.cost, cost_per_block(&read_upgrades(&sized)));
    }
}

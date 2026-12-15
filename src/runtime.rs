// Pure Mining Gadgets logic for slice 1 (standalone crate lib, injected as
// `crate::game::mininggadgets`). No game access lives here: the per-block FE
// cost of a shot, the FE a shot must reserve, the blocks a shot collects on the
// aimed face, which of those are legal targets, how long one block takes, and
// how much of a target list a buffer pays for.
//
// Upstream's `MiningGadget` holds the trigger down: every tick it ray-casts to
// `beamRange`, collects the blocks of the aimed plane (`MiningCollect.collect`),
// replaces each with a `renderblock` that counts down `floor(hardness * 30 /
// toolSpeed)`, and charges `getEnergyCost(stack)` FE once when a block reaches
// zero. Slice 1 keeps the arithmetic and the target shape, fires once per
// right-click, and charges the same per-block price.

pub type Pos = [i32; 3];

/// `Config.MININGGADGET_MAXPOWER` (default `maxPower`): the gadget's FE buffer.
pub const MAX_ENERGY: i32 = 1_000_000;
/// `Config.MININGGADGET_BASECOST` (default `baseCost`): FE for one block.
pub const BASE_COST: i32 = 200;
/// `MiningProperties.MIN_RANGE`: the default beam reach, in blocks.
pub const MIN_BEAM_RANGE: i32 = 5;
/// The gadget's own mining speed, as upstream's `getHardness` starts it.
pub const TOOL_SPEED: f32 = 8.0;
/// The largest range a `size_3` upgrade allows (a 7 x 7 plane).
pub const MAX_RANGE: i32 = 7;

/// One installed upgrade, as the gadget's `mininggadgets:upgrades` component
/// keeps it: the upgrade's own name and whether the player left it active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradeEntry {
    pub name: String,
    pub active: bool,
}

impl UpgradeEntry {
    /// An active upgrade called `name`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            active: true,
        }
    }
}

/// How a gadget's mining plane grows around the aimed block
/// (`MiningProperties.SizeMode`): `auto` flattens the plane underfoot,
/// `normal` keeps it centred on the aimed block, `pathway` digs upward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    dead_code,
    reason = "slice 1 always mines in Auto; the other two shapes are pure and tested"
)]
pub enum SizeMode {
    #[default]
    Auto,
    Normal,
    Pathway,
}

/// The one field of an NBT compound that decides a target (`BlockState`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Candidate {
    pub air: bool,
    pub fluid: bool,
    pub waterlogged: bool,
    pub hardness: f32,
    pub block_entity: bool,
    pub door: bool,
}

/// The base name an upgrade name belongs to: `fortune_2` is a `fortune`, and
/// `battery_creative` a `battery`, as upstream's enum builds its base names.
pub fn base_name(name: &str) -> &str {
    match name.rsplit_once('_') {
        Some((base, last))
            if !base.is_empty()
                && (last == "creative" || last.chars().all(|c| c.is_ascii_digit())) =>
        {
            base
        }
        _ => name,
    }
}

/// `Upgrade.getCostPerBlock` for an upgrade's name, in FE; 0 for a name this
/// table does not know and for the upgrades that charge somewhere else (a
/// battery, a size, a range) or charge per operation (freezing, light).
pub fn upgrade_cost(name: &str) -> i32 {
    match base_name(name) {
        "silk" => 100,
        "void_junk" => 10,
        "magnet" => 25,
        "fortune" => match &name[name.len().saturating_sub(1)..] {
            "1" => 30,
            "2" => 60,
            "3" => 100,
            _ => 30,
        },
        "efficiency" => match &name[name.len().saturating_sub(1)..] {
            "1" => 10,
            "2" => 20,
            "3" => 30,
            "4" => 40,
            "5" => 50,
            _ => 10,
        },
        _ => 0,
    }
}

/// `Upgrade.getTier`: the tier a name carries, 0 when it has none (upstream's
/// `-1`; a creative battery is tier 4).
fn upgrade_tier(name: &str) -> i32 {
    let last = match name.rsplit_once('_') {
        Some((base, last)) if base == base_name(name) => last,
        _ => return 0,
    };
    match base_name(name) {
        "size" | "fortune" | "battery" | "range" | "efficiency" => match last {
            "creative" => 4,
            "1" => 1,
            "2" => 2,
            "3" => 3,
            "4" => 4,
            "5" => 5,
            _ => 0,
        },
        _ => 0,
    }
}

/// The upgrade with the same base name, as `UpgradeTools.getUpgradeFromList`
/// matches tiered names (`fortune_2` is a `fortune_1`).
pub fn find<'a>(upgrades: &'a [UpgradeEntry], name: &str) -> Option<&'a UpgradeEntry> {
    let wanted = base_name(name);
    upgrades
        .iter()
        .find(|entry| base_name(&entry.name) == wanted)
}

/// Whether the given upgrade is installed and left active
/// (`UpgradeTools.containsActiveUpgrade`).
pub fn active(upgrades: &[UpgradeEntry], name: &str) -> bool {
    find(upgrades, name).is_some_and(|entry| entry.active)
}

/// Whether broken blocks' drops go straight to the firing player
/// (`containsActiveUpgradeFromList(upgrades, MAGNET)`), as
/// `RenderBlockTileEntity` routes them.
pub fn magnet_active(upgrades: &[UpgradeEntry]) -> bool {
    active(upgrades, "magnet")
}

/// Whether a void-active break may drop at all. `drop_matches[i]` is whether
/// drop `i` matches any filter; the caller only asks when void is active
/// (upstream computes `blockAllowed` outright otherwise).
pub fn block_allowed(whitelist: bool, filter_count: usize, drop_matches: &[bool]) -> bool {
    if drop_matches.is_empty() {
        return false;
    }
    if filter_count == 0 {
        return true;
    }
    drop_matches
        .iter()
        .any(|matches| if whitelist { *matches } else { !*matches })
}

/// Where a laser break's drops go: the ground, the firing player's
/// inventory (magnet), or nowhere (voided).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropRoute {
    Ground,
    Magnet,
    Void,
}

/// FE one frozen neighbour cell costs (`Config.UPGRADECOST_FREEZE`, default
/// `upgradeFreeze` 100; charged per converted cell, never per block).
pub const FREEZE_COST: i32 = 100;

/// Whether broken blocks freeze their fluid neighbours
/// (`containsActiveUpgradeFromList(upgrades, FREEZING)`).
pub fn freezing_active(upgrades: &[UpgradeEntry]) -> bool {
    active(upgrades, "freezing")
}

/// What freezing does to one neighbour cell of a just-broken block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeOutcome {
    /// Nothing: no fluid there, or a fluid freezing does not touch.
    None,
    /// A waterlogged block: clear the water, keep the block.
    Unwaterlog,
    /// Still water becomes packed ice.
    PackedIce,
    /// Still lava becomes obsidian.
    Obsidian,
    /// Flowing water or lava becomes cobblestone.
    Cobblestone,
}

/// The freeze outcome for a neighbour cell: `fluid` is its fluid's registry
/// id (`"minecraft:water"` / `"minecraft:lava"`, empty for none).
pub fn freeze_outcome(fluid: &str, is_source: bool, waterlogged: bool) -> FreezeOutcome {
    if waterlogged {
        return FreezeOutcome::Unwaterlog;
    }
    match fluid {
        "minecraft:water" if is_source => FreezeOutcome::PackedIce,
        "minecraft:lava" if is_source => FreezeOutcome::Obsidian,
        "minecraft:water" | "minecraft:lava" => FreezeOutcome::Cobblestone,
        _ => FreezeOutcome::None,
    }
}

/// FE one placed light block costs (`Config.UPGRADECOST_LIGHT`, default
/// `upgradeLight` 100; charged per placement, never per block).
pub const LIGHT_COST: i32 = 100;

/// Whether broken blocks also place light (`containsActiveUpgrade(stack,
/// LIGHT_PLACER)`), as the mining tick places after its loop.
pub fn light_placer_active(upgrades: &[UpgradeEntry]) -> bool {
    active(upgrades, "light_placer")
}

/// The light placement cell for an aimed block: the cell past the hit face,
/// shifted `range / 2` cells right (counter-clockwise around up from the
/// face; clockwise from the player's facing on a vertical face, upstream's
/// `relative(side).relative(right, range/2)`).
pub fn light_cell(start: Pos, face: Pos, range: i32, player_facing: Pos) -> Pos {
    let right = if face[1] != 0 {
        [-player_facing[2], 0, player_facing[0]]
    } else {
        [face[2], 0, -face[0]]
    };
    let amt = (range / 2).max(0);
    [
        start[0] + face[0] + right[0] * amt,
        start[1] + face[1],
        start[2] + face[2] + right[2] * amt,
    ]
}

/// Whether a light block places here: the cell is air, its brightest layer
/// is dim (`<= 7`), and the buffer holds strictly more than the cost.
pub fn light_places(brightness: i32, cell_air: bool, energy: i32) -> bool {
    cell_air && brightness <= 7 && energy > LIGHT_COST
}

/// Why an insert was refused: the base name is already installed, or the
/// name is not one of the mod's upgrades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertRefusal {
    Duplicate,
    Unknown,
}

/// Insert one upgrade into the list, as the table's insert does: append it
/// active, unless its base name is already present or it is unknown. Silk
/// and fortune cancel each other: inserting either while the other is
/// present (in any state) installs the new card switched off.
pub fn apply_insert(
    upgrades: &[UpgradeEntry],
    name: &str,
) -> Result<Vec<UpgradeEntry>, InsertRefusal> {
    if !known_upgrade(name) {
        return Err(InsertRefusal::Unknown);
    }
    if find(upgrades, name).is_some() {
        return Err(InsertRefusal::Duplicate);
    }
    let conflict = match base_name(name) {
        "silk" => find(upgrades, "fortune_1").is_some(),
        "fortune" => find(upgrades, "silk").is_some(),
        _ => false,
    };
    let mut next = upgrades.to_vec();
    next.push(UpgradeEntry {
        name: name.to_owned(),
        active: !conflict,
    });
    Ok(next)
}

/// Why an extract was refused: no entry carries that exact name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractRefusal {
    Absent,
}

/// Remove the entry with this exact upgrade name (the table's extract
/// matches `getName().equals`, never a tier sibling).
pub fn apply_extract(
    upgrades: &[UpgradeEntry],
    name: &str,
) -> Result<Vec<UpgradeEntry>, ExtractRefusal> {
    if !upgrades.iter().any(|entry| entry.name == name) {
        return Err(ExtractRefusal::Absent);
    }
    Ok(upgrades
        .iter()
        .filter(|entry| entry.name != name)
        .cloned()
        .collect())
}

/// The route for one break: void is the outer gate (a disallowed break
/// drops nothing, magnet included), magnet routes inside it.
pub fn drop_route(void_active: bool, magnet_active: bool, allowed: bool) -> DropRoute {
    if void_active && !allowed {
        DropRoute::Void
    } else if magnet_active {
        DropRoute::Magnet
    } else {
        DropRoute::Ground
    }
}

/// The tier of the installed upgrade with this base name, 0 when there is none
/// (`Upgrade.getTier`; `battery_creative` is tier 4).
pub fn tier(upgrades: &[UpgradeEntry], name: &str) -> i32 {
    find(upgrades, name)
        .filter(|entry| entry.active)
        .map_or(0, |entry| upgrade_tier(&entry.name))
}

/// `MiningGadget.getEnergyCost`: the FE one broken block costs — the base plus
/// every active upgrade's per-block cost. A creative battery makes it 0.
pub fn cost_per_block(upgrades: &[UpgradeEntry]) -> i32 {
    if tier(upgrades, "battery_1") == 4 {
        return 0;
    }
    let added: i32 = upgrades
        .iter()
        .filter(|entry| entry.active)
        .map(|entry| upgrade_cost(&entry.name))
        .sum();
    BASE_COST.saturating_add(added)
}

/// `MiningGadget.canMine`'s reserve: a shot with `range > 1` must hold
/// `cost * range * range` FE, so a plane is only started when it can be paid
/// for (upstream then still charges per block).
pub fn reserve(upgrades: &[UpgradeEntry], range: i32) -> i32 {
    let side = range.clamp(1, MAX_RANGE);
    cost_per_block(upgrades).saturating_mul(side.saturating_mul(side))
}

/// The largest mining range the installed upgrades allow: 1 without a size
/// upgrade, else `2 * tier + 1` (3, 5, 7).
pub fn max_range(upgrades: &[UpgradeEntry]) -> i32 {
    let tier = tier(upgrades, "size_1");
    if tier <= 0 {
        1
    } else {
        (2 * tier + 1).clamp(1, MAX_RANGE)
    }
}

/// A range as the gadget may hold it: odd, at least 1, at most [`MAX_RANGE`].
pub fn clamp_range(range: i32) -> i32 {
    let range = range.clamp(1, MAX_RANGE);
    if range % 2 == 0 { range + 1 } else { range }
}

/// How many of `targets` blocks a buffer of `energy` FE pays for, in order;
/// a free gadget (`cost <= 0`) pays for all of them.
pub fn affordable(energy: i32, cost: i32, targets: usize) -> usize {
    if cost <= 0 {
        return targets;
    }
    let paid = energy.max(0) / cost;
    (paid.max(0) as usize).min(targets)
}

/// `MiningCollect.isValid`: air, a fluid that is not a waterlogged block, an
/// unbreakable block (hardness below 0), a block entity and a door are not
/// targets.
pub fn is_valid(candidate: &Candidate) -> bool {
    !candidate.air
        && (!candidate.fluid || candidate.waterlogged)
        && candidate.hardness >= 0.0
        && !candidate.block_entity
        && !candidate.door
}

/// `Direction.fromYRot`: the horizontal direction a yaw faces, as unit vectors
/// (`[0,0,1]` is south, `[1,0,0]` east).
pub fn facing_from_yaw(yaw: f64) -> Pos {
    // Vanilla's `VALUES` for `fromYRot`, one per 90 degrees from south.
    const FACINGS: [Pos; 4] = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];
    let quarter = (yaw / 90.0 + 0.5).floor() as i32 & 3;
    FACINGS[quarter as usize]
}

/// `Direction.getClockWise` around the Y axis (north, east, south, west); any
/// other vector is returned unchanged.
pub fn clockwise(direction: Pos) -> Pos {
    match direction {
        [0, 0, -1] => [1, 0, 0],
        [1, 0, 0] => [0, 0, 1],
        [0, 0, 1] => [-1, 0, 0],
        [-1, 0, 0] => [0, 0, -1],
        other => other,
    }
}

/// `Direction.getCounterClockWise` around the Y axis.
pub fn counter_clockwise(direction: Pos) -> Pos {
    match direction {
        [0, 0, -1] => [-1, 0, 0],
        [-1, 0, 0] => [0, 0, 1],
        [0, 0, 1] => [1, 0, 0],
        [1, 0, 0] => [0, 0, -1],
        other => other,
    }
}

fn negate(direction: Pos) -> Pos {
    [-direction[0], -direction[1], -direction[2]]
}

fn offset(start: Pos, direction: Pos, amount: i32) -> Pos {
    [
        start[0] + direction[0] * amount,
        start[1] + direction[1] * amount,
        start[2] + direction[2] * amount,
    ]
}

/// `MiningCollect.collect`: the block to mine around `start`, on the face
/// `face` of it, for a gadget of `range` and `size_mode`. The result is every
/// position of the plane, before the caller drops the illegal ones; a `range`
/// of 1 is only `start`.
pub fn collect(
    start: Pos,
    face: Pos,
    player_facing: Pos,
    range: i32,
    size_mode: SizeMode,
    player_y: f64,
) -> Vec<Pos> {
    let range = clamp_range(range);
    if range == 1 {
        return vec![start];
    }
    // A face pointing up or down makes the plane horizontal; the player's
    // facing stands in for "up" there, as upstream does.
    let vertical = face[0] == 0 && face[2] == 0;
    let up = if vertical { player_facing } else { [0, 1, 0] };
    let down = negate(up);
    let right = if vertical {
        clockwise(up)
    } else {
        counter_clockwise(face)
    };
    let left = negate(right);

    let middle = (range - 1) / 2;
    let mut up_range = middle;
    let mut down_range = middle;
    if !vertical && range > 3 {
        let flatten = match size_mode {
            // Aimed at something near the feet: dig upward from the floor.
            SizeMode::Auto => (player_y - f64::from(start[1])).abs() < 2.0,
            SizeMode::Pathway => true,
            SizeMode::Normal => false,
        };
        if flatten {
            down_range = 1;
            up_range = range - 2;
        }
    }

    let top_left = offset(offset(start, up, up_range), left, middle);
    let bottom_right = offset(offset(start, down, down_range), right, middle);
    let mut positions = Vec::with_capacity((range * range) as usize);
    for x in min_max(top_left[0], bottom_right[0]) {
        for y in min_max(top_left[1], bottom_right[1]) {
            for z in min_max(top_left[2], bottom_right[2]) {
                positions.push([x, y, z]);
            }
        }
    }
    positions
}

fn min_max(a: i32, b: i32) -> std::ops::RangeInclusive<i32> {
    a.min(b)..=a.max(b)
}

/// `MiningGadget.getHardness`: the ticks one block takes — the aimed plane's
/// average `hardness * 30 / toolSpeed`, scaled by the range, at least 1.
/// `efficiency` is the active efficiency tier, `haste` the Haste *level* (1 for
/// Haste I, 2 for Haste II, 0 when absent), `fatigue` whether Mining Fatigue is
/// on. The level, not the amplifier: Haste I has amplifier 0, and taking that
/// for "no Haste" made the first level do nothing.
pub fn break_ticks(
    hardness: &[f32],
    range: i32,
    efficiency: i32,
    haste: i32,
    fatigue: bool,
) -> i32 {
    let mut tool_speed = TOOL_SPEED;
    if efficiency > 0 {
        let tier = efficiency as f32;
        tool_speed += tier * tier + 1.0;
    }
    if haste > 0 {
        let level = haste as f32;
        tool_speed += tool_speed * (level * 20.0 / 100.0);
    }
    if fatigue {
        tool_speed /= 3.0;
    }
    let average = if hardness.is_empty() {
        0.0
    } else {
        let total: f32 = hardness.iter().map(|value| value * 30.0 / tool_speed).sum();
        total / hardness.len() as f32
    };
    let ticks = (average * range.clamp(1, MAX_RANGE) as f32).floor();
    (ticks as i32).max(1)
}

/// The damage a gadget stack shows on its bar: how much of the buffer is gone,
/// as the engine's bar reads a stack's damage out of its item's `max_damage`.
pub fn bar_damage(energy: i32) -> u32 {
    (MAX_ENERGY - energy.clamp(0, MAX_ENERGY)) as u32
}

/// The gadget buffer's capacity for the installed upgrades: upstream's
/// `UpgradeBatteryLevels` power for the installed battery tier, replacing the
/// base buffer rather than adding to it (`EnergyStorageItemstack.updatedMaxEnergy`
/// sets the max outright). Defaults at v1.18.8 (`Config`): tier 1 battery1
/// 2,000,000, tier 2 battery2 5,000,000, tier 3 battery3 10,000,000, creative
/// `Integer.MAX_VALUE`; no battery (or an inactive one) is `MAX_ENERGY`.
pub fn capacity(upgrades: &[UpgradeEntry]) -> i32 {
    match tier(upgrades, "battery_1") {
        1 => 2_000_000,
        2 => 5_000_000,
        3 => 10_000_000,
        4 => i32::MAX,
        _ => MAX_ENERGY,
    }
}

/// The bar damage within the item's fixed `max_damage` (1,000,000): the missing
/// share of `capacity`, as upstream's bar ratio `stored/max` reads. At the base
/// capacity this is [`bar_damage`].
pub fn bar_damage_for(energy: i32, capacity: i32) -> u32 {
    let cap = i64::from(capacity).max(1);
    let held = i64::from(energy).clamp(0, cap);
    ((i64::from(MAX_ENERGY) * (cap - held)) / cap) as u32
}

/// The face of the block at `block` that the hit point `point` lies on: the
/// axis the point is furthest from the block's centre on, and its sign. A ray
/// that met nothing outside the centre (a bounding-box hit exactly on the
/// middle) reads as the top face.
pub fn face_of(point: [f64; 3], block: Pos) -> Pos {
    let mut best = (0.0_f64, 0);
    for axis in 0..3 {
        let delta = (point[axis] - (f64::from(block[axis]) + 0.5)).abs();
        if delta > best.0 {
            best = (delta, axis);
        }
    }
    if best.0 == 0.0 {
        return [0, 1, 0];
    }
    let mut face = [0; 3];
    face[best.1] = if point[best.1] > f64::from(block[best.1]) + 0.5 {
        1
    } else {
        -1
    };
    face
}

/// Whether `name` is one of the mod's upgrades (`Upgrade.valueOf`), so a typo
/// is refused instead of stored on a gadget.
pub fn known_upgrade(name: &str) -> bool {
    const FLAT: [&str; 6] = [
        "empty",
        "silk",
        "void_junk",
        "magnet",
        "freezing",
        "light_placer",
    ];
    if FLAT.contains(&name) {
        return true;
    }
    let (base, tier) = match name.rsplit_once('_') {
        Some(pair) => pair,
        None => return false,
    };
    let highest = match base {
        "size" | "fortune" | "range" => 3,
        "battery" => 4,
        "efficiency" => 5,
        _ => return false,
    };
    if base == "battery" && tier == "creative" {
        return true;
    }
    tier.parse::<u32>()
        .is_ok_and(|tier| (1..=highest).contains(&tier))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upgrades(names: &[&str]) -> Vec<UpgradeEntry> {
        names.iter().map(|name| UpgradeEntry::new(name)).collect()
    }

    #[test]
    fn a_gadget_with_no_upgrades_costs_the_base_price() {
        assert_eq!(cost_per_block(&[]), BASE_COST);
        assert_eq!(cost_per_block(&[]), 200);
    }

    #[test]
    fn an_active_upgrade_adds_its_cost_and_an_inactive_one_does_not() {
        assert_eq!(cost_per_block(&upgrades(&["silk"])), 300);
        assert_eq!(cost_per_block(&upgrades(&["fortune_2"])), 260);
        let mut off = upgrades(&["silk"]);
        off[0].active = false;
        assert_eq!(cost_per_block(&off), 200);
        assert_eq!(
            cost_per_block(&upgrades(&["efficiency_5", "fortune_3", "magnet"])),
            200 + 50 + 100 + 25
        );
    }

    #[test]
    fn an_unknown_upgrade_costs_nothing() {
        assert_eq!(upgrade_cost("bogus"), 0);
        assert_eq!(upgrade_cost("upgrade_empty"), 0);
        assert_eq!(cost_per_block(&upgrades(&["bogus"])), BASE_COST);
        // A size or a range upgrade is free per block; it widens the plane.
        assert_eq!(cost_per_block(&upgrades(&["size_3", "range_3"])), 200);
    }

    #[test]
    fn a_creative_battery_makes_every_block_free() {
        assert_eq!(cost_per_block(&upgrades(&["battery_creative"])), 0);
        assert_eq!(cost_per_block(&upgrades(&["battery_creative", "silk"])), 0);
    }

    #[test]
    fn the_reserve_scales_with_the_range() {
        assert_eq!(reserve(&[], 1), 200);
        assert_eq!(reserve(&[], 3), 200 * 9);
        assert_eq!(reserve(&upgrades(&["silk"]), 5), 300 * 25);
        assert_eq!(reserve(&upgrades(&["battery_creative"]), 7), 0);
    }

    #[test]
    fn the_range_comes_from_the_size_upgrade() {
        assert_eq!(max_range(&[]), 1);
        assert_eq!(max_range(&upgrades(&["size_1"])), 3);
        assert_eq!(max_range(&upgrades(&["size_2"])), 5);
        assert_eq!(max_range(&upgrades(&["size_3"])), 7);
        let mut off = upgrades(&["size_2"]);
        off[0].active = false;
        assert_eq!(max_range(&off), 1);
    }

    #[test]
    fn a_range_is_odd_and_bounded() {
        assert_eq!(clamp_range(0), 1);
        assert_eq!(clamp_range(1), 1);
        assert_eq!(clamp_range(2), 3);
        assert_eq!(clamp_range(4), 5);
        assert_eq!(clamp_range(99), MAX_RANGE);
    }

    #[test]
    fn at_most_the_blocks_the_buffer_pays_for() {
        assert_eq!(affordable(1000, 200, 1), 1);
        assert_eq!(affordable(1000, 200, 9), 5);
        assert_eq!(affordable(199, 200, 1), 0);
        assert_eq!(affordable(0, 0, 7), 7);
        assert_eq!(affordable(500, 0, 3), 3);
        assert_eq!(affordable(-40, 200, 3), 0);
    }

    #[test]
    fn air_fluid_and_unbreakable_blocks_are_not_targets() {
        let solid = Candidate {
            hardness: 1.5,
            ..Candidate::default()
        };
        assert!(is_valid(&solid));
        assert!(!is_valid(&Candidate { air: true, ..solid }));
        assert!(!is_valid(&Candidate {
            fluid: true,
            ..solid
        }));
        assert!(!is_valid(&Candidate {
            hardness: -1.0,
            ..solid
        }));
    }

    #[test]
    fn a_waterlogged_block_is_a_target() {
        assert!(is_valid(&Candidate {
            fluid: true,
            waterlogged: true,
            hardness: 2.0,
            ..Candidate::default()
        }));
    }

    #[test]
    fn a_block_entity_or_a_door_is_not_a_target() {
        let solid = Candidate {
            hardness: 2.5,
            ..Candidate::default()
        };
        assert!(!is_valid(&Candidate {
            block_entity: true,
            ..solid
        }));
        assert!(!is_valid(&Candidate {
            door: true,
            ..solid
        }));
    }

    #[test]
    fn yaw_maps_to_vanillas_facings() {
        assert_eq!(facing_from_yaw(0.0), [0, 0, 1]);
        assert_eq!(facing_from_yaw(90.0), [-1, 0, 0]);
        assert_eq!(facing_from_yaw(180.0), [0, 0, -1]);
        assert_eq!(facing_from_yaw(-90.0), [1, 0, 0]);
        assert_eq!(facing_from_yaw(270.0), [1, 0, 0]);
    }

    #[test]
    fn the_horizontal_compass_turns_one_way_only() {
        let north = [0, 0, -1];
        assert_eq!(clockwise(north), [1, 0, 0]);
        assert_eq!(clockwise([1, 0, 0]), [0, 0, 1]);
        assert_eq!(counter_clockwise(north), [-1, 0, 0]);
        assert_eq!(counter_clockwise([0, 0, 1]), [1, 0, 0]);
        // A vertical direction has no horizontal turn.
        assert_eq!(clockwise([0, 1, 0]), [0, 1, 0]);
    }

    #[test]
    fn range_one_collects_only_the_aimed_block() {
        let start = [4, 70, -3];
        assert_eq!(
            collect(start, [0, 1, 0], [0, 0, 1], 1, SizeMode::Auto, 70.0),
            vec![start]
        );
    }

    #[test]
    fn a_three_range_makes_the_aimed_face_a_square() {
        // Aimed at a block's top: the plane is the 3 x 3 around it, flat.
        let got = collect([0, 64, 0], [0, 1, 0], [0, 0, 1], 3, SizeMode::Normal, 70.0);
        assert_eq!(got.len(), 9);
        assert!(got.iter().all(|pos| pos[1] == 64));
        assert!(got.contains(&[0, 64, 0]));
        assert!(got.contains(&[1, 64, 1]));
        assert!(got.contains(&[-1, 64, -1]));
        // Aimed at a block's north face: the plane is vertical, in x and y.
        let got = collect([0, 64, 0], [0, 0, -1], [0, 0, 1], 3, SizeMode::Normal, 70.0);
        assert_eq!(got.len(), 9);
        assert!(got.iter().all(|pos| pos[2] == 0));
        assert!(got.contains(&[0, 65, 0]));
        assert!(got.contains(&[0, 63, 0]));
    }

    #[test]
    fn a_pathway_digs_upward_from_the_floor() {
        // A range-5 pathway on a floor block: one row under the aimed block
        // and three above it, 5 wide.
        let got = collect(
            [0, 64, 0],
            [0, 0, -1],
            [0, 0, 1],
            5,
            SizeMode::Pathway,
            65.0,
        );
        assert_eq!(got.len(), 25);
        assert!(got.iter().all(|pos| pos[1] >= 63 && pos[1] <= 67));
        assert!(got.contains(&[0, 63, 0]));
        assert!(got.contains(&[0, 67, 0]));
        assert!(!got.contains(&[0, 62, 0]));
    }

    #[test]
    fn auto_flattens_the_plane_underfoot() {
        // Standing at the aimed block's level: the plane goes up, like a pathway.
        let flat = collect([0, 64, 0], [0, 0, -1], [0, 0, 1], 5, SizeMode::Auto, 64.6);
        assert_eq!(flat.len(), 25);
        assert!(flat.iter().all(|pos| pos[1] >= 63));
        // Aimed well above the feet: the plane stays centred.
        let centred = collect([0, 70, 0], [0, 0, -1], [0, 0, 1], 5, SizeMode::Auto, 64.0);
        assert_eq!(centred.len(), 25);
        assert!(centred.contains(&[0, 68, 0]));
        assert!(centred.contains(&[0, 72, 0]));
        // A small range is never flattened.
        let small = collect([0, 70, 0], [0, 0, -1], [0, 0, 1], 3, SizeMode::Auto, 64.0);
        assert_eq!(small.len(), 9);
        assert!(small.contains(&[0, 69, 0]));
    }

    #[test]
    fn break_ticks_follow_the_hardness_and_the_tool_speed() {
        // Stone: 1.5 * 30 / 8 = 5.625, floored.
        assert_eq!(break_ticks(&[1.5], 1, 0, 0, false), 5);
        // Dirt (0.5) is quicker, obsidian (50) is slower.
        assert_eq!(break_ticks(&[0.5], 1, 0, 0, false), 1);
        assert_eq!(break_ticks(&[50.0], 1, 0, 0, false), 187);
        // A plane averages its blocks and scales by the range.
        assert_eq!(break_ticks(&[1.5, 1.5, 1.5, 1.5], 3, 0, 0, false), 16);
        assert_eq!(break_ticks(&[1.5, 3.0], 1, 0, 0, false), 8);
    }

    #[test]
    fn efficiency_and_haste_shorten_the_break_and_fatigue_lengthens_it() {
        // Efficiency 3: toolSpeed = 8 + (9 + 1) = 18 -> 1.5 * 30 / 18 = 2.5.
        assert_eq!(break_ticks(&[1.5], 1, 3, 0, false), 2);
        // Haste I: toolSpeed * 1.2 (8 -> 9.6, 1.5 * 30 / 9.6 = 4.68).
        assert_eq!(break_ticks(&[1.5], 1, 0, 0, false), 5);
        assert_eq!(break_ticks(&[1.5], 1, 0, 1, false), 4);
        // Haste II: toolSpeed * 1.4 (8 -> 11.2, 1.5 * 30 / 11.2 = 4.02).
        assert_eq!(break_ticks(&[1.5], 1, 0, 2, false), 4);
        // Mining Fatigue divides the speed by 3.
        assert_eq!(break_ticks(&[1.5], 1, 0, 0, true), 16);
    }

    #[test]
    fn a_break_always_takes_at_least_one_tick() {
        assert_eq!(break_ticks(&[0.0], 1, 0, 0, false), 1);
        assert_eq!(break_ticks(&[], 1, 0, 0, false), 1);
    }

    #[test]
    fn the_bar_shows_the_charge_that_is_missing() {
        assert_eq!(bar_damage(MAX_ENERGY), 0);
        assert_eq!(bar_damage(0), MAX_ENERGY as u32);
        assert_eq!(bar_damage(200), MAX_ENERGY as u32 - 200);
        // A value outside the buffer never makes the bar negative.
        assert_eq!(bar_damage(-5), MAX_ENERGY as u32);
        assert_eq!(bar_damage(MAX_ENERGY + 5), 0);
    }

    #[test]
    fn battery_tiers_set_the_capacity() {
        // Config defaults at v1.18.8: maxPower 1000000, battery1 2000000,
        // battery2 5000000, battery3 10000000; creative is Integer.MAX_VALUE.
        assert_eq!(capacity(&[]), 1_000_000);
        assert_eq!(capacity(&upgrades(&["silk"])), 1_000_000);
        assert_eq!(capacity(&upgrades(&["battery_1"])), 2_000_000);
        assert_eq!(capacity(&upgrades(&["battery_2"])), 5_000_000);
        assert_eq!(capacity(&upgrades(&["battery_3"])), 10_000_000);
        assert_eq!(capacity(&upgrades(&["battery_creative"])), i32::MAX);
    }

    #[test]
    fn magnet_is_active_only_when_installed_and_left_on() {
        assert!(!magnet_active(&[]));
        assert!(magnet_active(&upgrades(&["magnet"])));
        assert!(!magnet_active(&upgrades(&["silk"])));
        let off = vec![UpgradeEntry {
            name: "magnet".to_owned(),
            active: false,
        }];
        assert!(
            !magnet_active(&off),
            "a switched-off magnet collects nothing"
        );
    }

    #[test]
    fn magnet_costs_225_a_block_with_the_reserve_scaling() {
        // Config defaults: baseCost 200 + upgradeMagnet 25.
        assert_eq!(cost_per_block(&upgrades(&["magnet"])), 225);
        assert_eq!(reserve(&upgrades(&["magnet"]), 3), 2025);
        // A creative battery still makes every block free, magnet included.
        assert_eq!(
            cost_per_block(&upgrades(&["magnet", "battery_creative"])),
            0
        );
    }

    #[test]
    fn an_empty_filter_list_allows_everything() {
        // RenderBlockTileEntity.blockAllowed: filters.isEmpty() -> true.
        assert!(block_allowed(true, 0, &[false]));
        assert!(block_allowed(false, 0, &[true]));
        assert!(block_allowed(true, 0, &[false, false]));
    }

    #[test]
    fn no_drops_means_not_allowed() {
        // The matcher loop never runs on an empty drop list.
        assert!(!block_allowed(true, 0, &[]));
        assert!(!block_allowed(false, 1, &[]));
    }

    #[test]
    fn whitelist_allows_only_a_matching_drop() {
        assert!(block_allowed(true, 1, &[true]));
        assert!(!block_allowed(true, 1, &[false]));
        // Any one passing drop allows the whole block's drops.
        assert!(block_allowed(true, 2, &[false, true]));
        assert!(!block_allowed(true, 2, &[false, false]));
    }

    #[test]
    fn blacklist_allows_only_a_nonmatching_drop() {
        assert!(!block_allowed(false, 1, &[true]));
        assert!(block_allowed(false, 1, &[false]));
        assert!(block_allowed(false, 2, &[true, false]));
        assert!(!block_allowed(false, 2, &[true, true]));
    }

    #[test]
    fn void_wins_over_magnet_and_magnet_over_ground() {
        assert_eq!(drop_route(true, true, false), DropRoute::Void);
        assert_eq!(drop_route(true, false, false), DropRoute::Void);
        assert_eq!(drop_route(true, true, true), DropRoute::Magnet);
        assert_eq!(drop_route(true, false, true), DropRoute::Ground);
        // Without void the allowed flag is never consulted upstream.
        assert_eq!(drop_route(false, true, false), DropRoute::Magnet);
        assert_eq!(drop_route(false, false, false), DropRoute::Ground);
    }

    #[test]
    fn void_costs_210_and_void_with_magnet_235() {
        // Config defaults: baseCost 200 + upgradeVoid 10 (+ upgradeMagnet 25).
        assert_eq!(cost_per_block(&upgrades(&["void_junk"])), 210);
        assert_eq!(cost_per_block(&upgrades(&["void_junk", "magnet"])), 235);
        assert_eq!(reserve(&upgrades(&["void_junk"]), 3), 1890);
    }

    #[test]
    fn freezing_is_active_only_when_installed_and_left_on() {
        assert!(!freezing_active(&[]));
        assert!(freezing_active(&upgrades(&["freezing"])));
        assert!(!freezing_active(&upgrades(&["magnet"])));
        let off = vec![UpgradeEntry {
            name: "freezing".to_owned(),
            active: false,
        }];
        assert!(
            !freezing_active(&off),
            "a switched-off freezing freezes nothing"
        );
    }

    #[test]
    fn freeze_targets_follow_the_fluid_and_its_source_state() {
        assert_eq!(
            freeze_outcome("minecraft:water", true, false),
            FreezeOutcome::PackedIce
        );
        assert_eq!(
            freeze_outcome("minecraft:lava", true, false),
            FreezeOutcome::Obsidian
        );
        assert_eq!(
            freeze_outcome("minecraft:water", false, false),
            FreezeOutcome::Cobblestone
        );
        assert_eq!(
            freeze_outcome("minecraft:lava", false, false),
            FreezeOutcome::Cobblestone
        );
        // A waterlogged neighbour only loses its water, whatever the
        // replacement state would have been.
        assert_eq!(
            freeze_outcome("minecraft:water", true, true),
            FreezeOutcome::Unwaterlog
        );
        assert_eq!(freeze_outcome("", false, false), FreezeOutcome::None);
        assert_eq!(
            freeze_outcome("minecraft:milk", true, false),
            FreezeOutcome::None
        );
    }

    #[test]
    fn freezing_costs_per_converted_cell_not_per_block() {
        assert_eq!(FREEZE_COST, 100);
        // The per-block price is unchanged: freezing charges per operation.
        assert_eq!(cost_per_block(&upgrades(&["freezing"])), BASE_COST);
        assert_eq!(cost_per_block(&upgrades(&["freezing", "magnet"])), 225);
    }

    #[test]
    fn light_placer_is_active_only_when_installed_and_left_on() {
        assert!(!light_placer_active(&[]));
        assert!(light_placer_active(&upgrades(&["light_placer"])));
        let off = vec![UpgradeEntry {
            name: "light_placer".to_owned(),
            active: false,
        }];
        assert!(!light_placer_active(&off));
    }

    #[test]
    fn the_light_cell_sits_past_the_face_shifted_right_by_half_range() {
        // West face, range 1: the air cell in front of the aimed block.
        assert_eq!(
            light_cell([202, 101, 0], [-1, 0, 0], 1, [1, 0, 0]),
            [201, 101, 0]
        );
        // West face, range 3: one step counter-clockwise (south) too.
        assert_eq!(
            light_cell([202, 101, 0], [-1, 0, 0], 3, [1, 0, 0]),
            [201, 101, 1]
        );
        // Top face, range 3, facing north: clockwise from facing is east.
        assert_eq!(
            light_cell([202, 101, 0], [0, 1, 0], 3, [0, 0, -1]),
            [203, 102, 0]
        );
        // Bottom face, range 5, facing east: clockwise is south, two steps.
        assert_eq!(
            light_cell([202, 101, 0], [0, -1, 0], 5, [1, 0, 0]),
            [202, 100, 2]
        );
        // South face, range 7: counter-clockwise is east, three steps.
        assert_eq!(
            light_cell([202, 101, 0], [0, 0, 1], 7, [0, 0, 1]),
            [205, 101, 1]
        );
    }

    #[test]
    fn light_places_only_in_dim_air_with_more_than_the_cost() {
        assert!(light_places(7, true, LIGHT_COST + 1));
        assert!(light_places(0, true, LIGHT_COST + 1));
        assert!(!light_places(8, true, LIGHT_COST + 1), "brighter than 7");
        assert!(!light_places(0, false, LIGHT_COST + 1), "cell occupied");
        assert!(
            !light_places(0, true, LIGHT_COST),
            "energy must exceed the cost"
        );
        assert!(!light_places(0, true, 0));
    }

    #[test]
    fn light_placer_costs_per_placement_not_per_block() {
        assert_eq!(LIGHT_COST, 100);
        // The per-block price is unchanged: light charges per placement.
        assert_eq!(cost_per_block(&upgrades(&["light_placer"])), BASE_COST);
        assert_eq!(cost_per_block(&upgrades(&["light_placer", "magnet"])), 225);
    }

    #[test]
    fn insert_appends_the_card_active() {
        assert_eq!(
            apply_insert(&[], "magnet"),
            Ok(vec![UpgradeEntry::new("magnet")])
        );
        assert_eq!(
            apply_insert(&upgrades(&["silk"]), "magnet"),
            Ok(vec![UpgradeEntry::new("silk"), UpgradeEntry::new("magnet")])
        );
    }

    #[test]
    fn insert_refuses_a_duplicate_base_and_an_unknown_name() {
        assert_eq!(
            apply_insert(&upgrades(&["fortune_2"]), "fortune_3"),
            Err(InsertRefusal::Duplicate)
        );
        assert_eq!(
            apply_insert(&upgrades(&["silk"]), "silk"),
            Err(InsertRefusal::Duplicate)
        );
        assert_eq!(apply_insert(&[], "bogus"), Err(InsertRefusal::Unknown));
    }

    #[test]
    fn silk_and_fortune_switch_each_other_off_on_insert() {
        // Inserting silk with fortune present installs silk switched off.
        assert_eq!(
            apply_insert(&upgrades(&["fortune_2"]), "silk"),
            Ok(vec![
                UpgradeEntry::new("fortune_2"),
                UpgradeEntry {
                    name: "silk".to_owned(),
                    active: false,
                },
            ])
        );
        // Inserting fortune with silk present installs fortune switched off
        // (the existing silk entry is untouched, as upstream leaves it).
        assert_eq!(
            apply_insert(&upgrades(&["silk"]), "fortune_1"),
            Ok(vec![
                UpgradeEntry::new("silk"),
                UpgradeEntry {
                    name: "fortune_1".to_owned(),
                    active: false,
                },
            ])
        );
        // Presence-based: even an inactive fortune switches silk off.
        let off = vec![UpgradeEntry {
            name: "fortune_1".to_owned(),
            active: false,
        }];
        assert_eq!(
            apply_insert(&off, "silk"),
            Ok(vec![
                UpgradeEntry {
                    name: "fortune_1".to_owned(),
                    active: false,
                },
                UpgradeEntry {
                    name: "silk".to_owned(),
                    active: false,
                },
            ])
        );
    }

    #[test]
    fn extract_removes_only_the_exact_name() {
        let installed = upgrades(&["magnet", "silk", "fortune_2"]);
        assert_eq!(
            apply_extract(&installed, "silk"),
            Ok(upgrades(&["magnet", "fortune_2"]))
        );
        // A tier sibling does not match (upstream getName().equals).
        assert_eq!(
            apply_extract(&installed, "fortune_1"),
            Err(ExtractRefusal::Absent)
        );
        assert_eq!(
            apply_extract(&installed, "void_junk"),
            Err(ExtractRefusal::Absent)
        );
        assert_eq!(apply_extract(&[], "magnet"), Err(ExtractRefusal::Absent));
    }

    #[test]
    fn an_inactive_battery_leaves_the_base_capacity() {
        let off = vec![UpgradeEntry {
            name: "battery_1".to_owned(),
            active: false,
        }];
        assert_eq!(capacity(&off), 1_000_000);
    }

    #[test]
    fn the_bar_scales_with_the_capacity() {
        assert_eq!(bar_damage_for(2_000_000, 2_000_000), 0);
        assert_eq!(bar_damage_for(0, 2_000_000), MAX_ENERGY as u32);
        // Three quarters full of a 2,000,000 buffer shows a quarter missing
        // of the item's own 1,000,000 damage range.
        assert_eq!(bar_damage_for(1_500_000, 2_000_000), 250_000);
        assert_eq!(bar_damage_for(1_000_000, 2_000_000), 500_000);
        // Outside the buffer clamps, as bar_damage always has.
        assert_eq!(bar_damage_for(-5, 2_000_000), MAX_ENERGY as u32);
        assert_eq!(bar_damage_for(3_000_000, 2_000_000), 0);
        // The base capacity keeps bar_damage's readings.
        assert_eq!(bar_damage_for(9800, MAX_ENERGY), bar_damage(9800));
    }

    #[test]
    fn an_upgrade_is_found_by_its_base_name_and_keeps_its_tier() {
        let installed = upgrades(&["fortune_2", "efficiency_4", "battery_creative"]);
        assert!(active(&installed, "fortune_1"));
        assert!(active(&installed, "efficiency_1"));
        assert!(!active(&installed, "silk"));
        assert_eq!(tier(&installed, "fortune_1"), 2);
        assert_eq!(tier(&installed, "efficiency_1"), 4);
        assert_eq!(tier(&installed, "battery_1"), 4);
        assert_eq!(tier(&installed, "size_1"), 0);
        assert_eq!(
            find(&installed, "efficiency_1").map(|entry| entry.name.as_str()),
            Some("efficiency_4")
        );
    }

    #[test]
    fn a_hit_point_reads_the_face_it_met() {
        let block = [5, 64, 3];
        assert_eq!(face_of([5.5, 64.9, 3.5], block), [0, 1, 0]);
        assert_eq!(face_of([5.5, 64.1, 3.5], block), [0, -1, 0]);
        assert_eq!(face_of([4.98, 64.5, 3.5], block), [-1, 0, 0]);
        assert_eq!(face_of([6.02, 64.5, 3.5], block), [1, 0, 0]);
        assert_eq!(face_of([5.5, 64.5, 2.98], block), [0, 0, -1]);
        assert_eq!(face_of([5.5, 64.5, 4.02], block), [0, 0, 1]);
        // The centre of the block is no face at all, so the top is used.
        assert_eq!(face_of([5.5, 64.5, 3.5], block), [0, 1, 0]);
    }

    #[test]
    fn only_the_jars_upgrade_names_are_known() {
        for name in [
            "empty",
            "silk",
            "void_junk",
            "magnet",
            "freezing",
            "light_placer",
            "size_1",
            "size_3",
            "fortune_1",
            "fortune_3",
            "battery_1",
            "battery_creative",
            "range_2",
            "efficiency_1",
            "efficiency_5",
        ] {
            assert!(known_upgrade(name), "{name} is an upgrade");
        }
        for name in ["bogus", "size_4", "fortune", "efficiency_6", "silk_1", ""] {
            assert!(!known_upgrade(name), "{name} is not an upgrade");
        }
    }
}

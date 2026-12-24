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
pub enum SizeMode {
    #[default]
    Auto,
    Normal,
    Pathway,
}

impl SizeMode {
    /// The next mode a Mode press selects, upstream's `nextSizeMode`: the
    /// ordinals wrap `auto -> normal -> pathway -> auto`.
    pub fn next(self) -> Self {
        match self {
            SizeMode::Auto => SizeMode::Normal,
            SizeMode::Normal => SizeMode::Pathway,
            SizeMode::Pathway => SizeMode::Auto,
        }
    }

    /// The mode's stored name, upstream's `SizeMode` base names
    /// (`auto`, `normal`, `pathway`).
    pub fn name(self) -> &'static str {
        match self {
            SizeMode::Auto => "auto",
            SizeMode::Normal => "normal",
            SizeMode::Pathway => "pathway",
        }
    }

    /// The mode's screen label, upstream's `getTooltip` text.
    pub fn label(self) -> &'static str {
        match self {
            SizeMode::Auto => "Automatic",
            SizeMode::Normal => "Normal Mode",
            SizeMode::Pathway => "2 Down (Pathways)",
        }
    }

    /// The mode a stored name reads, `None` for an unknown one.
    pub fn from_name(name: &str) -> Option<Self> {
        [SizeMode::Auto, SizeMode::Normal, SizeMode::Pathway]
            .into_iter()
            .find(|mode| mode.name() == name)
    }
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

/// The modification table menu's id.
pub const TABLE_MENU: &str = "mininggadgets:modificationtable";

/// Whether this menu's slot rules answer for a placement: slot 0 (the
/// gadget slot) accepts only gadget items; every other slot keeps the
/// game's own rules (`None`).
pub fn menu_slot_accepts(menu: &str, slot: usize, item_is_gadget: bool) -> Option<bool> {
    if menu != TABLE_MENU {
        return None;
    }
    if slot == 0 {
        Some(item_is_gadget)
    } else if slot <= GHOST_SLOTS {
        Some(!item_is_gadget)
    } else {
        None
    }
}

/// The upgrade a shift-click should install, when the clicked stack is one
/// of this mod's upgrade cards sitting in the player's side of the menu.
/// The card's upgrade name, or `None` to leave the move to the game.
pub fn quick_move_insert(container_slots: usize, slot: usize, stack_item: &str) -> Option<String> {
    if slot < container_slots {
        return None;
    }
    stack_item
        .strip_prefix("mininggadgets:upgrade_")
        .map(str::to_owned)
}

/// The table container's slot count: slot 0 is the gadget, slots
/// 1..=30 are the filter ghost slots.
pub const TABLE_SLOTS: usize = 31;

/// How many filter ghost slots the table screen carries (upstream's
/// filter handler size).
pub const GHOST_SLOTS: usize = 30;

/// A ghost slot holds one filter item, never a stack (upstream
/// `GhostSlot.getMaxStackSize`).
pub const GHOST_MAX_STACK: u32 = 1;

/// The menu button id the table screen's Extract button sends.
pub const EXTRACT_BUTTON_ID: i32 = 0;

/// The menu button id the filter-mode toggle button sends.
pub const TOGGLE_BUTTON_ID: i32 = 1;

/// The menu button id the filter-clear button sends.
pub const CLEAR_BUTTON_ID: i32 = 2;

/// The Extract button's rect `[x, y, width, height]` in panel coordinates:
/// in the button row under the gadget slot.
pub const EXTRACT_BUTTON_RECT: [f32; 4] = [68.0, 148.0, 40.0, 12.0];

/// The filter-mode toggle button's rect, right of Extract.
pub const TOGGLE_BUTTON_RECT: [f32; 4] = [116.0, 148.0, 44.0, 12.0];

/// The filter-clear button's rect, left of Extract.
pub const CLEAR_BUTTON_RECT: [f32; 4] = [16.0, 148.0, 44.0, 12.0];

/// The menu button id the settings Size button sends.
pub const SIZE_BUTTON_ID: i32 = 3;

/// The Size button's rect, centred under the button row: it cycles the
/// mining range 1 -> 3 -> 5 ... wrapping at the maximum the installed
/// size upgrades allow (upstream's size button).
pub const SIZE_BUTTON_RECT: [f32; 4] = [61.0, 166.0, 54.0, 12.0];

/// The menu button id base for the upgrade toggle squares: square `i`
/// (for [`TOGGLEABLE_UPGRADES`]`[i]`) sends `TOGGLE_SQUARE_BASE + i`.
pub const TOGGLE_SQUARE_BASE: i32 = 10;

/// The upgrades with settings toggle squares, in upstream enum order
/// (the toggleable subset: silk, fortune tiers, efficiency tiers).
pub const TOGGLEABLE_UPGRADES: [&str; 9] = [
    "silk",
    "fortune_1",
    "fortune_2",
    "fortune_3",
    "efficiency_1",
    "efficiency_2",
    "efficiency_3",
    "efficiency_4",
    "efficiency_5",
];

/// A toggle square's rect `[x, y, width, height]`: twelve across the
/// panel in the row above the buttons, one per toggleable upgrade.
pub fn toggle_square_rect(index: usize) -> [f32; 4] {
    [8.0 + 13.0 * index as f32, 114.0, 12.0, 12.0]
}

/// The mining range after one Size-button press (upstream
/// `MiningGadget.changeRange`): at the maximum it wraps to 1, below it
/// steps up by 2 (1 -> 3 -> 5 ...), and a maximum of 1 stays 1.
pub fn next_mining_range(current: i32, max: i32) -> i32 {
    if max <= 1 || current >= max {
        1
    } else {
        current + 2
    }
}

/// One settings toggle press on the installed list (upstream
/// `UpgradeTools.updateUpgrade`): the named entry's active flag flips,
/// and pressing silk switches an active fortune entry off (pressing a
/// fortune switches an active silk off) whether or not the pressed
/// upgrade is installed.
pub fn toggle_upgrade(upgrades: &[UpgradeEntry], name: &str) -> Vec<UpgradeEntry> {
    let pressed_base = base_name(name);
    upgrades
        .iter()
        .map(|entry| {
            let mut active = entry.active;
            if active
                && ((base_name(&entry.name) == "fortune" && pressed_base == "silk")
                    || (entry.name == "silk" && pressed_base == "fortune"))
            {
                active = false;
            }
            if entry.name == name {
                active = !entry.active;
            }
            UpgradeEntry {
                name: entry.name.clone(),
                active,
            }
        })
        .collect()
}

/// A toggle square's shaded state: 0 absent, 1 installed but inactive,
/// 2 installed and active.
pub fn upgrade_toggle_state(upgrades: &[UpgradeEntry], name: &str) -> i32 {
    upgrades
        .iter()
        .find(|entry| entry.name == name)
        .map_or(0, |entry| if entry.active { 2 } else { 1 })
}

/// The menu button id for a press at panel-relative GUI point `at`, over
/// any of the screen's three drawn controls, or `None` elsewhere.
pub fn table_button_at(at: [f32; 2]) -> Option<i32> {
    let inside = |rect: [f32; 4]| {
        let [x, y, width, height] = rect;
        at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height
    };
    if inside(EXTRACT_BUTTON_RECT) {
        return Some(EXTRACT_BUTTON_ID);
    }
    if inside(TOGGLE_BUTTON_RECT) {
        return Some(TOGGLE_BUTTON_ID);
    }
    if inside(CLEAR_BUTTON_RECT) {
        return Some(CLEAR_BUTTON_ID);
    }
    if inside(SIZE_BUTTON_RECT) {
        return Some(SIZE_BUTTON_ID);
    }
    TOGGLEABLE_UPGRADES
        .iter()
        .enumerate()
        .find_map(|(index, _)| {
            inside(toggle_square_rect(index))
                .then(|| TOGGLE_SQUARE_BASE + i32::try_from(index).unwrap_or(0))
        })
}

/// The filter ids the ghost slots spell, in slot order with duplicates
/// and empty slots dropped: what the gadget's filters component carries.
pub fn ghost_filter_ids(ghosts: &[Option<String>]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for ghost in ghosts.iter().flatten() {
        if !ids.contains(ghost) {
            ids.push(ghost.clone());
        }
    }
    ids
}

/// The ghost slots a stored filter list starts from: the first
/// [`GHOST_SLOTS`] ids in their slots, the rest empty.
pub fn ghost_slots_from_filters(filters: &[String]) -> Vec<Option<String>> {
    let mut slots: Vec<Option<String>> = filters
        .iter()
        .take(GHOST_SLOTS)
        .cloned()
        .map(Some)
        .collect();
    slots.resize(GHOST_SLOTS, None);
    slots
}

/// The menu button id for a press at panel-relative GUI point `at`, or
/// `None` when the point is on no drawn control of ours.
pub fn extract_button_at(at: [f32; 2]) -> Option<i32> {
    let [x, y, width, height] = EXTRACT_BUTTON_RECT;
    (at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height)
        .then_some(EXTRACT_BUTTON_ID)
}

/// The Extract button's centre in panel coordinates: the point a harness
/// mouse click lands on.
pub fn extract_button_center() -> [f32; 2] {
    let [x, y, width, height] = EXTRACT_BUTTON_RECT;
    [x + width / 2.0, y + height / 2.0]
}

/// The table screen's card row: one square per installed upgrade, under the
/// Size button. Twelve fit across the panel.
pub const CARD_SLOTS: usize = 12;

/// The block entity data slot the table's tick sync publishes the installed
/// card count in (`data[1..10]` are the toggle-square states).
pub const CARD_COUNT_SLOT: usize = 10;

/// The installed card count the table screen reads from a block entity's
/// menu data: `data[CARD_COUNT_SLOT]`, absent or negative as none.
pub fn upgrade_card_count(data: &[i32]) -> usize {
    data.get(CARD_COUNT_SLOT)
        .copied()
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0)
}

/// A card square's rect `[x, y, width, height]` in panel coordinates:
/// the row between the toggle squares and the button row.
pub fn card_rect(index: usize) -> [f32; 4] {
    [8.0 + 13.0 * index as f32, 132.0, 12.0, 12.0]
}

/// The card square at a panel point, when `count` cards are drawn: an index
/// below both `count` and [`CARD_SLOTS`], else `None`.
pub fn card_at(at: [f32; 2], count: usize) -> Option<usize> {
    (0..count.min(CARD_SLOTS)).find(|&index| {
        let [x, y, width, height] = card_rect(index);
        at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height
    })
}

/// The menu button id base for "extract the card at index i": an Extract
/// press with card i selected sends `EXTRACT_CARD_BASE + i`.
pub const EXTRACT_CARD_BASE: i32 = 100;

/// The id an Extract press sends: the plain button with nothing selected,
/// else the selected card's.
pub fn extract_button_id(selected: Option<usize>) -> i32 {
    match selected.and_then(|index| i32::try_from(index).ok()) {
        Some(index) => EXTRACT_CARD_BASE + index,
        None => EXTRACT_BUTTON_ID,
    }
}

/// The card index an Extract button id names, when it carries one.
pub fn extract_card_index(id: i32) -> Option<usize> {
    usize::try_from(id.checked_sub(EXTRACT_CARD_BASE)?).ok()
}

/// The upgrade an Extract press removes: the selected card's exact name when
/// that card is still installed, else the most recently installed entry
/// (upstream clicks a named card icon; the button without a selection keeps
/// the pre-selection behaviour). `None` when nothing is installed.
pub fn extract_target_at(upgrades: &[UpgradeEntry], selected: Option<usize>) -> Option<String> {
    selected
        .and_then(|index| upgrades.get(index))
        .or_else(|| upgrades.last())
        .map(|entry| entry.name.clone())
}

// ---------------------------------------------------------------------------
// The standalone settings screen (the gadget's own mod screen)
// ---------------------------------------------------------------------------

/// The settings screen's panel `[x, y, width, height]` in GUI pixels.
pub const SETTINGS_PANEL: [f32; 4] = [8.0, 8.0, 220.0, 96.0];

/// The Size button's rect, under the title.
pub const SETTINGS_SIZE_RECT: [f32; 4] = [16.0, 28.0, 120.0, 14.0];

/// A toggle square's rect on the settings screen: twelve across in one row
/// under the beam slider, one per [`TOGGLEABLE_UPGRADES`] entry.
pub fn settings_square_rect(index: usize) -> [f32; 4] {
    [10.0 + 13.0 * index as f32, 74.0, 12.0, 12.0]
}

/// The Mode button's rect, under the Size button (upstream's size-mode
/// control, which cycles the mining plane's shape).
pub const SETTINGS_MODE_RECT: [f32; 4] = [16.0, 44.0, 120.0, 14.0];

/// The beam-range slider's track rect, between the Mode button and the
/// toggle squares.
pub const SETTINGS_BEAM_SLIDER: [f32; 4] = [16.0, 60.0, 120.0, 10.0];

/// The freeze-delay slider's track rect, under the toggle squares: upstream's
/// second slider (`MiningSettingScreen`'s `freezeDelaySlider`, 0..10 ticks).
pub const SETTINGS_FREEZE_SLIDER: [f32; 4] = [16.0, 92.0, 120.0, 10.0];

/// The freeze delay's range: upstream's slider runs 0..10 ticks.
pub const FREEZE_DELAY_MIN: i32 = 0;
pub const FREEZE_DELAY_MAX: i32 = 10;

/// The ghost idle timeout with no freeze delay set: the ten-tick regrow the
/// sweep has always used (upstream's "unmined ghosts regrow after 10 ticks").
pub const GHOST_IDLE_DEFAULT: u64 = 10;

/// The ghost idle timeout a freeze delay asks for: the slider's tick count,
/// clamped to its range. A ghost no gadget touches for this many server ticks
/// regrows (upstream's freeze delay throttles freeze particles instead; this
/// port has no freeze particles, so it drives the ghost's idle sweep).
pub fn ghost_idle_ticks(delay: i32) -> u64 {
    match delay.clamp(FREEZE_DELAY_MIN, FREEZE_DELAY_MAX) {
        0 => GHOST_IDLE_DEFAULT,
        ticks => u64::try_from(ticks).unwrap_or(GHOST_IDLE_DEFAULT),
    }
}

/// The Precision button's rect on the settings screen, right of the toggle
/// squares: upstream's precision-mode button (`MiningSettingScreen`), the
/// flag that ends the held use after a plane's countdown.
pub const SETTINGS_PRECISION_RECT: [f32; 4] = [140.0, 74.0, 72.0, 12.0];

/// The beam range's maximum: upstream `UpgradeTools.getMaxBeamRange(tier)`
/// = `(tier + 1) * 5`, the tier being the installed size upgrade's.
pub fn beam_max_range(upgrades: &[UpgradeEntry]) -> i32 {
    (tier(upgrades, "size_1") + 1) * 5
}

/// The slider's value at track point `x`: 1 at the left end, `max` at the
/// right, rounded to the nearest step and clamped to the track.
pub fn beam_from_slider(x: f32, max: i32) -> i32 {
    let max = max.max(1);
    let [x0, _, width, _] = SETTINGS_BEAM_SLIDER;
    if max == 1 || width <= 0.0 {
        return 1;
    }
    let fraction = ((x - x0) / width).clamp(0.0, 1.0);
    1 + (fraction * (max - 1) as f32).round() as i32
}

/// The knob centre for a slider value: [`beam_from_slider`]'s inverse.
pub fn beam_slider_x(value: i32, max: i32) -> f32 {
    let max = max.max(1);
    let [x0, _, width, _] = SETTINGS_BEAM_SLIDER;
    if max == 1 {
        return x0;
    }
    x0 + (value.clamp(1, max) - 1) as f32 / (max - 1) as f32 * width
}

/// The beam value a press at `at` asks for, `None` off the slider track.
pub fn beam_press_at(at: [f32; 2], max: i32) -> Option<i32> {
    let [x, y, width, height] = SETTINGS_BEAM_SLIDER;
    (at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height)
        .then(|| beam_from_slider(at[0], max))
}

/// The freeze delay at track point `x`: 0 at the left end, [`FREEZE_DELAY_MAX`]
/// at the right, rounded to the nearest step and clamped to the track.
pub fn freeze_from_slider(x: f32) -> i32 {
    let [x0, _, width, _] = SETTINGS_FREEZE_SLIDER;
    if width <= 0.0 {
        return FREEZE_DELAY_MAX;
    }
    let fraction = ((x - x0) / width).clamp(0.0, 1.0);
    FREEZE_DELAY_MIN + (fraction * (FREEZE_DELAY_MAX - FREEZE_DELAY_MIN) as f32).round() as i32
}

/// The knob centre for a freeze delay: [`freeze_from_slider`]'s inverse.
pub fn freeze_slider_x(value: i32) -> f32 {
    let [x0, _, width, _] = SETTINGS_FREEZE_SLIDER;
    let value = value.clamp(FREEZE_DELAY_MIN, FREEZE_DELAY_MAX);
    x0 + (value - FREEZE_DELAY_MIN) as f32 / (FREEZE_DELAY_MAX - FREEZE_DELAY_MIN) as f32 * width
}

/// The freeze delay a press at `at` asks for, `None` off the slider track.
pub fn freeze_press_at(at: [f32; 2]) -> Option<i32> {
    let [x, y, width, height] = SETTINGS_FREEZE_SLIDER;
    (at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height)
        .then(|| freeze_from_slider(at[0]))
}

/// One press on the settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPress {
    /// The Size button: cycle the mining range.
    Size,
    /// The Mode button: cycle the plane's shape.
    Mode,
    /// The Precision button: flip the flag that ends a held use after one
    /// plane (upstream's `stopUsingItem` in the block countdown).
    Precision,
    /// Toggle square `index` of [`TOGGLEABLE_UPGRADES`].
    Toggle(usize),
    /// The beam-range slider, at this value.
    Beam(i32),
    /// The freeze-delay slider, at this value.
    Freeze(i32),
    /// The Visuals button: opens the colours page (client-only).
    Visuals,
}

/// The press at GUI point `at`, or `None` off every control.
pub fn settings_press_at(at: [f32; 2]) -> Option<SettingsPress> {
    let inside = |rect: [f32; 4]| {
        let [x, y, width, height] = rect;
        at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height
    };
    if inside(SETTINGS_SIZE_RECT) {
        return Some(SettingsPress::Size);
    }
    if inside(SETTINGS_MODE_RECT) {
        return Some(SettingsPress::Mode);
    }
    if inside(SETTINGS_PRECISION_RECT) {
        return Some(SettingsPress::Precision);
    }
    if inside(SETTINGS_VISUALS_RECT) {
        return Some(SettingsPress::Visuals);
    }
    for (index, _) in TOGGLEABLE_UPGRADES.iter().enumerate() {
        if inside(settings_square_rect(index)) {
            return Some(SettingsPress::Toggle(index));
        }
    }
    None
}

/// The upgrade a toggle square stands for; an out-of-range index reads the
/// first square (the mapping is the harness's, and it never sends one).
fn toggleable(index: usize) -> &'static str {
    TOGGLEABLE_UPGRADES
        .get(index)
        .copied()
        .unwrap_or(TOGGLEABLE_UPGRADES[0])
}

/// The payload text a press sends to the server: `size`, `mode`, `precision`,
/// `toggle:<name>`, `beam:<value>` or `freeze:<value>`.
pub fn settings_payload(press: SettingsPress) -> String {
    match press {
        SettingsPress::Size => "size".to_owned(),
        SettingsPress::Mode => "mode".to_owned(),
        SettingsPress::Precision => "precision".to_owned(),
        SettingsPress::Toggle(index) => format!("toggle:{}", toggleable(index)),
        SettingsPress::Beam(value) => format!("beam:{value}"),
        SettingsPress::Freeze(value) => format!("freeze:{value}"),
        SettingsPress::Visuals => "visuals".to_owned(),
    }
}

/// The press a payload text names, `None` for an unknown text.
pub fn settings_press_from_payload(text: &str) -> Option<SettingsPress> {
    if text == "size" {
        return Some(SettingsPress::Size);
    }
    if text == "mode" {
        return Some(SettingsPress::Mode);
    }
    if text == "precision" {
        return Some(SettingsPress::Precision);
    }
    if let Some(value) = text.strip_prefix("beam:") {
        return value.parse().ok().map(SettingsPress::Beam);
    }
    if let Some(value) = text.strip_prefix("freeze:") {
        return value.parse().ok().map(SettingsPress::Freeze);
    }
    let name = text.strip_prefix("toggle:")?;
    TOGGLEABLE_UPGRADES
        .iter()
        .position(|upgrade| *upgrade == name)
        .map(SettingsPress::Toggle)
}

/// The gadget state after one settings press: the new range and upgrade
/// list. Size cycles the range within what the installed size upgrades
/// allow; a toggle flips the named upgrade (silk/fortune switch each other
/// off) and clamps the range to the new maximum; the mode and the beam slider
/// change neither.
pub fn settings_apply(
    press: SettingsPress,
    range: i32,
    upgrades: &[UpgradeEntry],
) -> (i32, Vec<UpgradeEntry>) {
    match press {
        SettingsPress::Size => {
            let max = max_range(upgrades);
            (
                next_mining_range(clamp_range(range), max).min(max),
                upgrades.to_vec(),
            )
        }
        SettingsPress::Toggle(index) => {
            let upgrades = toggle_upgrade(upgrades, toggleable(index));
            let max = max_range(&upgrades);
            (clamp_range(range).min(max), upgrades)
        }
        SettingsPress::Mode
        | SettingsPress::Precision
        | SettingsPress::Beam(_)
        | SettingsPress::Freeze(_)
        | SettingsPress::Visuals => (clamp_range(range), upgrades.to_vec()),
    }
}

/// The Precision button's label: the flag's state. Upstream's
/// `tooltip.screen.precision_mode` text, with the boolean spelled out.
pub fn settings_precision_label(precision: bool) -> String {
    format!("Precision: {}", if precision { "on" } else { "off" })
}

/// Whether a completed plane ends the held use: with precision mode on the
/// gadget stops using the item as soon as one plane's countdown fires
/// (upstream's `stopUsingItem` in `MiningGadget`'s block countdown).
pub fn precision_stops(precision: bool, plane_fired: bool) -> bool {
    precision && plane_fired
}

/// The Size button's label, upstream's `mininggadgets.tooltip.screen.size`
/// (`"Size: %1$d x %1$d"`).
pub fn settings_size_label(range: i32) -> String {
    format!("Size: {range} x {range}")
}

// ---------------------------------------------------------------------------
// The visuals page (laser colours and break style)
// ---------------------------------------------------------------------------

/// The main settings page's Visuals button: opens the colours page
/// (upstream's `tooltip.screen.visuals_menu` button).
pub const SETTINGS_VISUALS_RECT: [f32; 4] = [140.0, 44.0, 72.0, 14.0];

/// The six colour sliders' tracks, in GUI pixels: outer R/G/B in the left
/// column, inner R/G/B in the right, one row per channel (upstream's six
/// `ExtendedSlider`s, 0..255 each).
pub const VISUALS_SLIDERS: [[f32; 4]; 6] = [
    [16.0, 34.0, 70.0, 8.0],
    [16.0, 48.0, 70.0, 8.0],
    [16.0, 62.0, 70.0, 8.0],
    [126.0, 34.0, 70.0, 8.0],
    [126.0, 48.0, 70.0, 8.0],
    [126.0, 62.0, 70.0, 8.0],
];

/// The break-style button's rect on the visuals page (Shrink / Fade).
pub const VISUALS_BREAK_RECT: [f32; 4] = [16.0, 80.0, 100.0, 14.0];

/// The back button's rect on the visuals page (returns to the main page).
pub const VISUALS_BACK_RECT: [f32; 4] = [126.0, 80.0, 100.0, 14.0];

/// The preview swatches' rects: the outer bar and the inner bar drawn over it
/// in the chosen colours (upstream's two `fill` calls).
pub const VISUALS_PREVIEW_OUTER: [f32; 4] = [16.0, 96.0, 204.0, 6.0];
/// The inner colour's preview bar, over the outer one.
pub const VISUALS_PREVIEW_INNER: [f32; 4] = [16.0, 98.0, 204.0, 2.0];

/// The default outer laser colour: upstream's pure red.
pub const LASER_OUTER_DEFAULT: i32 = 0xFF0000;

/// The default inner laser colour: upstream's white core.
pub const LASER_INNER_DEFAULT: i32 = 0xFFFFFF;

/// One colour channel of a packed `0xRRGGBB` value: 0 red, 1 green, 2 blue.
pub fn colour_channel(packed: i32, channel: usize) -> i32 {
    if channel > 2 {
        return 0;
    }
    (packed >> (16 - 8 * channel as i32)) & 0xFF
}

/// The packed colour with one channel replaced, clamped to 0..=255.
pub fn with_colour_channel(packed: i32, channel: usize, value: i32) -> i32 {
    let channel = channel.min(2);
    let shift = 16 - 8 * channel as i32;
    let mask = !(0xFF_i32 << shift);
    (packed & 0x00FF_FFFF & mask) | (value.clamp(0, 255) << shift)
}

/// The ARGB the beam draw takes from a packed `0xRRGGBB` colour.
pub fn colour_argb(packed: i32) -> u32 {
    0xFF00_0000 | (packed as u32 & 0x00FF_FFFF)
}

/// One colour slider's track rect; an out-of-range index reads the last.
pub fn visual_slider(index: usize) -> [f32; 4] {
    VISUALS_SLIDERS[index.min(VISUALS_SLIDERS.len() - 1)]
}

/// The value slider `index` shows: 0..2 the outer colour's channels, 3..5 the
/// inner's.
pub fn visual_value(index: usize, outer: i32, inner: i32) -> i32 {
    let index = index.min(5);
    if index < 3 {
        colour_channel(outer, index)
    } else {
        colour_channel(inner, index - 3)
    }
}

/// The (outer, inner) colours after slider `index` moves to `value`.
pub fn visual_with(index: usize, outer: i32, inner: i32, value: i32) -> (i32, i32) {
    let index = index.min(5);
    if index < 3 {
        (with_colour_channel(outer, index, value), inner)
    } else {
        (outer, with_colour_channel(inner, index - 3, value))
    }
}

/// The slider value at track point `x`: 0 at the left end, 255 at the right.
pub fn visual_from_slider(index: usize, x: f32) -> i32 {
    let [x0, _, width, _] = visual_slider(index);
    if width <= 0.0 {
        return 0;
    }
    let fraction = ((x - x0) / width).clamp(0.0, 1.0);
    (fraction * 255.0).round() as i32
}

/// The knob centre for a slider value: [`visual_from_slider`]'s inverse.
pub fn visual_slider_x(index: usize, value: i32) -> f32 {
    let [x0, _, width, _] = visual_slider(index);
    x0 + value.clamp(0, 255) as f32 / 255.0 * width
}

/// One press on the visuals page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualPress {
    /// Colour slider `index` (0..6) at this value.
    Slider(usize, i32),
    /// The break-style button: Shrink <-> Fade.
    BreakType,
    /// The back button: the main page again (client-only).
    Back,
}

/// The press at GUI point `at` on the visuals page, or `None` off every
/// control.
pub fn visual_press_at(at: [f32; 2]) -> Option<VisualPress> {
    // A slider track is a range: its far edge is the last value, not outside.
    let on_track = |rect: [f32; 4]| {
        let [x, y, width, height] = rect;
        at[0] >= x && at[0] <= x + width && at[1] >= y && at[1] < y + height
    };
    let inside = |rect: [f32; 4]| {
        let [x, y, width, height] = rect;
        at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height
    };
    for index in 0..VISUALS_SLIDERS.len() {
        if on_track(visual_slider(index)) {
            let value = visual_from_slider(index, at[0]);
            return Some(VisualPress::Slider(index, value));
        }
    }
    if inside(VISUALS_BREAK_RECT) {
        return Some(VisualPress::BreakType);
    }
    if inside(VISUALS_BACK_RECT) {
        return Some(VisualPress::Back);
    }
    None
}

/// The payload text a press sends to the server: `color:<index>:<value>` or
/// `breaktype`; the back button sends nothing.
pub fn visual_payload(press: VisualPress) -> Option<String> {
    match press {
        VisualPress::Slider(index, value) => Some(format!("color:{index}:{value}")),
        VisualPress::BreakType => Some("breaktype".to_owned()),
        VisualPress::Back => None,
    }
}

/// The press a payload text names, `None` for an unknown text (or one out of
/// the sliders' range).
pub fn visual_press_from_payload(text: &str) -> Option<VisualPress> {
    if text == "breaktype" {
        return Some(VisualPress::BreakType);
    }
    let rest = text.strip_prefix("color:")?;
    let (index, value) = rest.split_once(':')?;
    let index: usize = index.parse().ok()?;
    let value: i32 = value.parse().ok()?;
    (index < VISUALS_SLIDERS.len() && (0..=255).contains(&value))
        .then_some(VisualPress::Slider(index, value))
}

/// How the ghost's breaking overlay plays as its countdown runs: upstream's
/// `BreakTypes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakStyle {
    /// The ghost shrinks with the crack stage (the port's long-standing draw).
    Shrink,
    /// The ghost keeps its size and fades instead.
    Fade,
}

/// The break style a stored int names: 0 shrink, anything else fade.
pub fn break_style(value: i32) -> BreakStyle {
    if value == 0 {
        BreakStyle::Shrink
    } else {
        BreakStyle::Fade
    }
}

/// The int a break style is stored as.
pub fn break_style_int(style: BreakStyle) -> i32 {
    match style {
        BreakStyle::Shrink => 0,
        BreakStyle::Fade => 1,
    }
}

/// The break style's lowercase name, as the info line prints it.
pub fn break_style_label(style: BreakStyle) -> &'static str {
    match style {
        BreakStyle::Shrink => "shrink",
        BreakStyle::Fade => "fade",
    }
}

/// The ghost's draw scale under a break style: shrink scales with the stage,
/// fade keeps the full size.
pub fn ghost_scale_styled(style: BreakStyle, stage: u8) -> f32 {
    match style {
        BreakStyle::Shrink => ghost_scale(stage),
        BreakStyle::Fade => 1.0,
    }
}

/// The ghost overlay's brightness under a break style: shrink keeps it, fade
/// dims it with the stage (the quad colour carries no alpha at this pin, so
/// fade is a dimming - a recorded semantic difference from upstream's alpha).
pub fn ghost_overlay_dim(style: BreakStyle, stage: u8) -> f32 {
    match style {
        BreakStyle::Shrink => 1.0,
        BreakStyle::Fade => 1.0 - 0.6 * f32::from(stage.min(9)) / 9.0,
    }
}

// The beam's outer colour default (upstream's pure red) is
// LASER_OUTER_DEFAULT; the core's is LASER_INNER_DEFAULT. The draw reads the
// gadget's stored colours instead of constants.

/// The beam line widths in screen pixels: outer glow and inner core.
pub const BEAM_WIDTH: f32 = 4.0;

/// The beam core's width in screen pixels.
pub const BEAM_CORE_WIDTH: f32 = 2.0;

/// The world point where a beam aimed at `block`'s `face` lands: the
/// block centre stepped half a block along the face normal.
pub fn beam_endpoint(block: [i32; 3], face: [i32; 3]) -> [f64; 3] {
    [
        f64::from(block[0]) + 0.5 + 0.5 * f64::from(face[0]),
        f64::from(block[1]) + 0.5 + 0.5 * f64::from(face[1]),
        f64::from(block[2]) + 0.5 + 0.5 * f64::from(face[2]),
    ]
}

/// One held-use tick of dig accumulation: returns the new
/// (target, ticks) and whether the countdown completed this tick.
/// A changed target restarts the count at 1 (firing at once when the
/// need is a single tick); no target clears the state.
pub fn dig_step(
    prev_target: Option<Pos>,
    prev_ticks: u32,
    target: Option<Pos>,
    need: i32,
) -> (Option<Pos>, u32, bool) {
    let Some(target) = target else {
        return (None, 0, false);
    };
    let ticks = if prev_target == Some(target) {
        prev_ticks + 1
    } else {
        1
    };
    if i32::try_from(ticks).unwrap_or(i32::MAX) >= need {
        (Some(target), 0, true)
    } else {
        (Some(target), ticks, false)
    }
}

/// Whether the beam draws for a held item and a crosshair hit: only
/// a held gadget aimed at a block draws, landing on that block's face.
pub fn beam_target(held_is_gadget: bool, hit: Option<([i32; 3], [i32; 3])>) -> Option<[f64; 3]> {
    (held_is_gadget && hit.is_some()).then(|| {
        let (block, face) = hit.expect("hit checked above");
        beam_endpoint(block, face)
    })
}

/// The shot a block click fires, clipped to the beam: upstream's use tick
/// ray-casts the beam range before it collects (`MiningGadget.java:422-427`),
/// so a click on a block the beam does not reach fires nothing. The game's
/// own click (block reach) is only the trigger; the shot is the clipped
/// ray's hit, and only when it lands on the clicked block.
pub fn beam_click_target(clicked: Pos, beam_hit: Option<(Pos, Pos)>) -> Option<(Pos, Pos)> {
    beam_hit.filter(|(block, _)| *block == clicked)
}

/// Half the beam quad's width in blocks (upstream's beam thickness is
/// of this order; the exact flicker/texture scroll is not carried).
pub const BEAM_HALF_WIDTH: f64 = 0.045;

/// The view basis for a Minecraft yaw/pitch in degrees: forward, right
/// and up unit vectors (yaw 0 faces +Z/south, pitch positive looks down).
pub fn view_axes(yaw_deg: f32, pitch_deg: f32) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let yaw = f64::from(yaw_deg).to_radians();
    let pitch = f64::from(pitch_deg).to_radians();
    let forward = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let right = [-yaw.cos(), 0.0, -yaw.sin()];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    (forward, right, up)
}

/// One beam ribbon quad's corners: `from`/`to` stepped half-width along
/// `axis` both ways (from-axis, from+axis, to+axis, to-axis).
pub fn beam_quad_corners(from: [f64; 3], to: [f64; 3], axis: [f64; 3], half: f64) -> [[f64; 3]; 4] {
    let step = |point: [f64; 3], sign: f64| {
        [
            point[0] + sign * half * axis[0],
            point[1] + sign * half * axis[1],
            point[2] + sign * half * axis[2],
        ]
    };
    [
        step(from, -1.0),
        step(from, 1.0),
        step(to, 1.0),
        step(to, -1.0),
    ]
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

/// The stored energy after `inserted` joins the list: upstream's
/// `EnergyStorageItemstack.updatedMaxEnergy` clamps the stored charge to the
/// new capacity, and inserting the creative battery then fills the buffer
/// outright (`ModificationTableCommands.insertButton` lines 62-63).
///
/// Only the inserted card fills: a creative battery already installed does
/// not top the buffer up when another card is inserted (upstream's branch is
/// the inserted battery card's own).
pub fn energy_after_insert(inserted: &str, upgrades: &[UpgradeEntry], before: i32) -> i32 {
    let cap = capacity(upgrades);
    let held = before.clamp(0, cap);
    if base_name(inserted) == "battery" && tier(upgrades, "battery_1") == 4 {
        cap
    } else {
        held
    }
}

/// The stored energy after an upgrade is removed (or the list cleared): the
/// same clamp to the smaller capacity, with no fill (`updatedMaxEnergy`).
pub fn energy_after_extract(upgrades: &[UpgradeEntry], before: i32) -> i32 {
    before.clamp(0, capacity(upgrades))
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

/// The ghost's crack stage: 0 when the countdown starts, rising to 9 just
/// before the block breaks (vanilla's `destroy_stage_0..9` overlay).
pub fn ghost_stage(ticks: u32, need: i32) -> u8 {
    let Ok(need) = u32::try_from(need) else {
        return 9;
    };
    if need <= 1 {
        return 9;
    }
    let stage = u64::from(ticks) * 10 / u64::from(need);
    u8::try_from(stage).map_or(9, |stage| stage.min(9))
}

/// Whether the ghost stands over the aimed cell on this held tick: a
/// countdown is running and the block takes more than the first tick.
pub fn ghost_shown(ticks: u32, need: i32) -> bool {
    ticks > 0 && need > 1
}

/// The full-face UV rectangle a crack quad maps: a sprite is 16 texels a side.
pub const GHOST_UV: [f32; 4] = [0.0, 0.0, 16.0, 16.0];

/// One face of the ghost cube for the crack overlay, inset by `inset`: the
/// six faces of the unit cube in the engine's face order (down, up, north,
/// south, west, east), each face's corners in a cyclic order around it.
pub fn ghost_faces(inset: f32) -> [[[f32; 3]; 4]; 6] {
    let lo = inset;
    let hi = 1.0 - inset;
    // Per face: (normal axis, plane, first other axis, second other axis).
    let faces = [
        (1, lo, 0, 2), // down
        (1, hi, 0, 2), // up
        (2, lo, 0, 1), // north
        (2, hi, 0, 1), // south
        (0, lo, 1, 2), // west
        (0, hi, 1, 2), // east
    ];
    let mut out = [[[0.0_f32; 3]; 4]; 6];
    for (index, (axis, plane, first, second)) in faces.into_iter().enumerate() {
        let mut corner = |position: usize, u: f32, v: f32| {
            let mut point = [0.0_f32; 3];
            point[axis] = plane;
            point[first] = u;
            point[second] = v;
            out[index][position] = point;
        };
        corner(0, lo, hi);
        corner(1, lo, lo);
        corner(2, hi, lo);
        corner(3, hi, hi);
    }
    out
}

/// The parts of a canonical block state text (`/setblock`'s form, what
/// `Host::block_state_string` writes): the block id and its properties in
/// order. `minecraft:oak_log[axis=x]` reads as the id and one property; a
/// text with no properties reads as the id alone with an empty list. None
/// for an empty id, a missing bracket or `=`, or an empty name or value.
pub fn state_text_parts(text: &str) -> Option<(&str, Vec<(&str, &str)>)> {
    let (id, rest) = match text.split_once('[') {
        Some((id, rest)) => (id, Some(rest)),
        None => (text, None),
    };
    if id.is_empty() {
        return None;
    }
    let mut properties = Vec::new();
    if let Some(rest) = rest {
        let inner = rest.strip_suffix(']')?;
        if inner.contains('[') {
            return None;
        }
        for pair in inner.split(',') {
            let (name, value) = pair.split_once('=')?;
            if name.is_empty() || value.is_empty() {
                return None;
            }
            properties.push((name, value));
        }
    }
    Some((id, properties))
}

/// The scale the ghost is drawn at for a crack stage: upstream's ghost
/// shrinks as its countdown runs, from full size at stage 0 to half at stage
/// 9, and regrows to full when the countdown resets.
pub fn ghost_scale(stage: u8) -> f32 {
    let stage = f32::from(stage.min(9));
    1.0 - 0.5 * (stage / 9.0)
}

/// Which standing ghosts to take back when the held plane changes: every
/// cell of `standing` the `plane` no longer holds, in the order given.
/// Cells both sets hold stay standing (they are restaged instead).
pub fn ghosts_to_restore(standing: &[Pos], plane: &[Pos]) -> Vec<Pos> {
    standing
        .iter()
        .copied()
        .filter(|cell| !plane.contains(cell))
        .collect()
}

/// The ghost cube's outline for the frame draw: each of the twelve edges as
/// two crossed ribbons of half-width `half`, so the frame shows from any
/// side, on the cube inset by `inset`. Each quad's corners run in a cyclic
/// order around it.
pub fn ghost_edge_quads(inset: f32, half: f32) -> Vec<[[f32; 3]; 4]> {
    let lo = inset;
    let hi = 1.0 - inset;
    let mut quads = Vec::with_capacity(24);
    for axis in 0..3 {
        let (first, second) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        for a in [lo, hi] {
            for b in [lo, hi] {
                let mut start = [0.0_f32; 3];
                let mut end = [0.0_f32; 3];
                start[axis] = lo;
                end[axis] = hi;
                start[first] = a;
                start[second] = b;
                end[first] = a;
                end[second] = b;
                for ribbon in [first, second] {
                    let mut quad = [[0.0_f32; 3]; 4];
                    for (corner, (point, sign)) in
                        quad.iter_mut()
                            .zip([(start, -1.0), (start, 1.0), (end, 1.0), (end, -1.0)])
                    {
                        *corner = point;
                        corner[ribbon] += sign * half;
                    }
                    quads.push(quad);
                }
            }
        }
    }
    quads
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
    fn inserting_the_creative_battery_fills_the_buffer() {
        // ModificationTableCommands.insertButton: updatedMaxEnergy, then for
        // the creative tier receiveEnergy(max - stored) - the buffer is full.
        assert_eq!(
            energy_after_insert("battery_creative", &upgrades(&["battery_creative"]), 10_000),
            i32::MAX
        );
        assert_eq!(
            energy_after_insert("battery_creative", &upgrades(&["battery_creative"]), 0),
            i32::MAX
        );
        // A plain battery only clamps the stored charge to its capacity.
        assert_eq!(
            energy_after_insert("battery_1", &upgrades(&["battery_1"]), 10_000),
            10_000
        );
        assert_eq!(
            energy_after_insert("battery_1", &upgrades(&["battery_1"]), 2_500_000),
            2_000_000
        );
        assert_eq!(
            energy_after_insert("silk", &upgrades(&["silk"]), 2_500_000),
            1_000_000
        );
        // Only the inserted card fills: with a creative battery already
        // installed, a drained buffer stays drained when another card goes in.
        assert_eq!(
            energy_after_insert("silk", &upgrades(&["battery_creative", "silk"]), 10_000),
            10_000
        );
    }

    #[test]
    fn removing_a_battery_clamps_the_buffer_to_the_restored_capacity() {
        assert_eq!(energy_after_extract(&[], i32::MAX), 1_000_000);
        assert_eq!(energy_after_extract(&[], 10_000), 10_000);
        assert_eq!(
            energy_after_extract(&upgrades(&["battery_2"]), 1_500_000),
            1_500_000
        );
        assert_eq!(
            energy_after_extract(&upgrades(&["battery_2"]), 6_000_000),
            5_000_000
        );
        assert_eq!(energy_after_extract(&[], 0), 0);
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
    fn the_table_slot_zero_accepts_only_gadgets() {
        assert_eq!(menu_slot_accepts(TABLE_MENU, 0, true), Some(true));
        assert_eq!(menu_slot_accepts(TABLE_MENU, 0, false), Some(false));
        // Ghost slots 1..=30 take anything but a gadget (upstream
        // GhostSlot.mayPlace); player-inventory backing slots past the
        // container keep the game's own rules.
        assert_eq!(menu_slot_accepts(TABLE_MENU, 1, false), Some(true));
        assert_eq!(menu_slot_accepts(TABLE_MENU, 30, true), Some(false));
        assert_eq!(menu_slot_accepts(TABLE_MENU, 31, false), None);
        assert_eq!(menu_slot_accepts(TABLE_MENU, 40, true), None);
        // Other menus are not ours to rule on.
        assert_eq!(menu_slot_accepts("minecraft:generic_9x3", 0, false), None);
    }

    #[test]
    fn the_three_button_row_maps_each_control() {
        assert_eq!(table_button_at([88.0, 154.0]), Some(EXTRACT_BUTTON_ID));
        assert_eq!(table_button_at([138.0, 154.0]), Some(TOGGLE_BUTTON_ID));
        assert_eq!(table_button_at([38.0, 154.0]), Some(CLEAR_BUTTON_ID));
        assert_eq!(table_button_at([88.0, 172.0]), Some(SIZE_BUTTON_ID));
        // Toggle squares: silk first, fortune_1 second, gaps between
        // squares send nothing.
        assert_eq!(table_button_at([14.0, 120.0]), Some(TOGGLE_SQUARE_BASE));
        assert_eq!(table_button_at([27.0, 120.0]), Some(TOGGLE_SQUARE_BASE + 1));
        assert_eq!(table_button_at([20.5, 120.0]), None);
        // Gadget slot, a ghost slot and dead panel space send nothing.
        assert_eq!(table_button_at([88.0, 98.0]), None);
        assert_eq!(table_button_at([20.0, 24.0]), None);
        assert_eq!(table_button_at([0.0, 0.0]), None);
    }

    #[test]
    fn the_size_button_cycles_odd_ranges_and_wraps() {
        assert_eq!(next_mining_range(1, 1), 1);
        assert_eq!(next_mining_range(1, 3), 3);
        assert_eq!(next_mining_range(3, 3), 1);
        assert_eq!(next_mining_range(1, 5), 3);
        assert_eq!(next_mining_range(3, 5), 5);
        assert_eq!(next_mining_range(5, 5), 1);
    }

    #[test]
    fn a_toggle_press_flips_and_silk_fortune_switch_each_other_off() {
        let on = upgrades(&["fortune_1"]);
        assert!(!toggle_upgrade(&on, "fortune_1")[0].active);
        let off = vec![UpgradeEntry {
            name: "fortune_1".to_owned(),
            active: false,
        }];
        assert!(toggle_upgrade(&off, "fortune_1")[0].active);
        // Pressing silk switches an active fortune off (even though the
        // flip itself targets silk, present or not).
        let both = upgrades(&["silk", "fortune_1"]);
        let pressed = toggle_upgrade(&both, "silk");
        assert!(!pressed[0].active);
        assert!(!pressed[1].active);
        // Pressing a fortune switches an active silk off.
        let both = upgrades(&["silk", "fortune_2"]);
        let pressed = toggle_upgrade(&both, "fortune_2");
        assert!(!pressed[0].active);
        assert!(!pressed[1].active);
        // An unrelated press leaves an active fortune alone.
        let kept = toggle_upgrade(&on, "magnet");
        assert!(kept[0].active);
        // Toggle square states: absent / inactive / active.
        assert_eq!(upgrade_toggle_state(&on, "silk"), 0);
        assert_eq!(upgrade_toggle_state(&off, "fortune_1"), 1);
        assert_eq!(upgrade_toggle_state(&on, "fortune_1"), 2);
    }

    #[test]
    fn ghost_slots_spell_the_filter_list_in_order() {
        let ghosts = vec![
            Some("minecraft:cobblestone".to_owned()),
            None,
            Some("minecraft:cobblestone".to_owned()),
            Some("minecraft:stone".to_owned()),
        ];
        assert_eq!(
            ghost_filter_ids(&ghosts),
            vec![
                "minecraft:cobblestone".to_owned(),
                "minecraft:stone".to_owned()
            ]
        );
        assert_eq!(ghost_filter_ids(&[None, None]), Vec::<String>::new());
        let slots = ghost_slots_from_filters(&["minecraft:cobblestone".to_owned()]);
        assert_eq!(slots.len(), GHOST_SLOTS);
        assert_eq!(slots[0].as_deref(), Some("minecraft:cobblestone"));
        assert_eq!(slots[1], None);
        assert_eq!(slots[GHOST_SLOTS - 1], None);
        let many: Vec<String> = (0..40).map(|i| format!("item_{i}")).collect();
        assert_eq!(ghost_slots_from_filters(&many).len(), GHOST_SLOTS);
    }

    #[test]
    fn shift_clicking_a_card_in_the_player_side_names_its_upgrade() {
        assert_eq!(
            quick_move_insert(1, 5, "mininggadgets:upgrade_magnet").as_deref(),
            Some("magnet")
        );
        assert_eq!(
            quick_move_insert(1, 36, "mininggadgets:upgrade_battery_1").as_deref(),
            Some("battery_1")
        );
        // The container's own slot, non-cards and other mods' cards move
        // as the game routes them.
        assert_eq!(
            quick_move_insert(1, 0, "mininggadgets:upgrade_magnet"),
            None
        );
        assert_eq!(quick_move_insert(1, 5, "minecraft:stone"), None);
        assert_eq!(quick_move_insert(1, 5, "mininggadgets:mininggadget"), None);
        assert_eq!(quick_move_insert(1, 5, "other:upgrade_magnet"), None);
    }

    #[test]
    fn only_the_extract_button_square_sends_the_extract_id() {
        assert_eq!(extract_button_at([88.0, 154.0]), Some(EXTRACT_BUTTON_ID));
        assert_eq!(extract_button_at([68.0, 148.0]), Some(EXTRACT_BUTTON_ID));
        assert_eq!(extract_button_at([107.9, 159.9]), Some(EXTRACT_BUTTON_ID));
        // The gadget slot above, the inventory label row and the panel
        // corners are not the button.
        assert_eq!(extract_button_at([88.0, 98.0]), None);
        assert_eq!(extract_button_at([88.0, 166.0]), None);
        assert_eq!(extract_button_at([0.0, 0.0]), None);
        assert_eq!(extract_button_center(), [88.0, 154.0]);
    }

    #[test]
    fn the_menu_data_names_the_installed_card_count() {
        assert_eq!(upgrade_card_count(&[]), 0);
        assert_eq!(upgrade_card_count(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0]), 0);
        let mut data = [0i32; CARD_COUNT_SLOT + 1];
        data[CARD_COUNT_SLOT] = 2;
        assert_eq!(upgrade_card_count(&data), 2);
        data[CARD_COUNT_SLOT] = -1;
        assert_eq!(upgrade_card_count(&data), 0);
    }

    #[test]
    fn the_card_row_maps_points_to_drawn_cards() {
        assert_eq!(card_rect(0), [8.0, 132.0, 12.0, 12.0]);
        assert_eq!(card_rect(2), [34.0, 132.0, 12.0, 12.0]);
        assert_eq!(card_at([14.0, 138.0], 2), Some(0));
        assert_eq!(card_at([27.0, 138.0], 2), Some(1));
        // A third square is not drawn when only two cards exist.
        assert_eq!(card_at([40.0, 138.0], 2), None);
        assert_eq!(card_at([40.0, 138.0], 3), Some(2));
        // Gaps, other rows and an empty row send nothing.
        assert_eq!(card_at([20.5, 138.0], 2), None);
        assert_eq!(card_at([14.0, 186.0], 2), None);
        assert_eq!(card_at([14.0, 138.0], 0), None);
        // More cards than squares: only the drawn squares are hit.
        let last = card_rect(CARD_SLOTS - 1);
        assert_eq!(
            card_at([last[0] + 1.0, 138.0], CARD_SLOTS + 5),
            Some(CARD_SLOTS - 1)
        );
    }

    #[test]
    fn the_extract_button_id_carries_the_selected_card() {
        assert_eq!(extract_button_id(None), EXTRACT_BUTTON_ID);
        assert_eq!(extract_button_id(Some(0)), EXTRACT_CARD_BASE);
        assert_eq!(extract_button_id(Some(3)), EXTRACT_CARD_BASE + 3);
        assert_eq!(extract_card_index(EXTRACT_CARD_BASE), Some(0));
        assert_eq!(extract_card_index(EXTRACT_CARD_BASE + 7), Some(7));
        // The plain button and ids below the base carry no card.
        assert_eq!(extract_card_index(EXTRACT_BUTTON_ID), None);
        assert_eq!(extract_card_index(TOGGLE_SQUARE_BASE), None);
        assert_eq!(extract_card_index(-1), None);
    }

    #[test]
    fn the_extract_button_targets_the_most_recent_upgrade() {
        assert_eq!(extract_target_at(&[], None), None);
        assert_eq!(extract_target_at(&[], Some(0)), None);
        let one = vec![UpgradeEntry {
            name: "magnet".to_owned(),
            active: true,
        }];
        assert_eq!(extract_target_at(&one, None).as_deref(), Some("magnet"));
        // Most recent wins, exact name kept even when switched off.
        let two = vec![
            UpgradeEntry {
                name: "fortune_1".to_owned(),
                active: true,
            },
            UpgradeEntry {
                name: "silk".to_owned(),
                active: false,
            },
        ];
        assert_eq!(extract_target_at(&two, None).as_deref(), Some("silk"));
        // A selected card is taken by its exact name, even when it is the
        // older one; a stale selection past the list falls back to the
        // most recent.
        assert_eq!(
            extract_target_at(&two, Some(0)).as_deref(),
            Some("fortune_1")
        );
        assert_eq!(extract_target_at(&two, Some(9)).as_deref(), Some("silk"));
    }

    #[test]
    fn the_beam_lands_on_the_aimed_face_and_only_for_a_gadget() {
        assert_eq!(
            beam_endpoint([202, 101, 0], [-1, 0, 0]),
            [202.0, 101.5, 0.5]
        );
        assert_eq!(beam_endpoint([202, 101, 0], [0, 1, 0]), [202.5, 102.0, 0.5]);
        assert_eq!(
            beam_endpoint([202, 101, 0], [0, 0, -1]),
            [202.5, 101.5, 0.0]
        );
        assert_eq!(
            beam_target(true, Some(([202, 101, 0], [-1, 0, 0]))),
            Some([202.0, 101.5, 0.5])
        );
        assert_eq!(beam_target(false, Some(([202, 101, 0], [-1, 0, 0]))), None);
        assert_eq!(beam_target(true, None), None);
        assert_eq!(colour_argb(LASER_OUTER_DEFAULT), 0xFFFF0000);
        assert_eq!(colour_argb(LASER_INNER_DEFAULT), 0xFFFFFFFF);
    }

    #[test]
    fn view_axes_follow_minecraft_yaw_pitch() {
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        let (f, r, u) = view_axes(0.0, 0.0);
        assert!(near(f, [0.0, 0.0, 1.0]) && near(r, [-1.0, 0.0, 0.0]) && near(u, [0.0, 1.0, 0.0]));
        let (f, r, u) = view_axes(90.0, 0.0);
        assert!(near(f, [-1.0, 0.0, 0.0]) && near(r, [0.0, 0.0, -1.0]) && near(u, [0.0, 1.0, 0.0]));
        let (f, r, u) = view_axes(0.0, 90.0);
        assert!(near(f, [0.0, -1.0, 0.0]) && near(r, [-1.0, 0.0, 0.0]) && near(u, [0.0, 0.0, 1.0]));
    }

    #[test]
    fn beam_quad_corners_step_along_the_axis() {
        assert_eq!(
            beam_quad_corners([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.5),
            [
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                [2.0, 0.5, 0.0],
                [2.0, -0.5, 0.0]
            ]
        );
    }

    #[test]
    fn dig_ticks_accumulate_per_target_until_the_countdown() {
        let a = [202, 101, 0];
        let b = [203, 101, 0];
        // First sight of a target counts 1 and does not fire at need 6.
        assert_eq!(dig_step(None, 0, Some(a), 6), (Some(a), 1, false));
        // Same target accumulates.
        assert_eq!(dig_step(Some(a), 1, Some(a), 6), (Some(a), 2, false));
        assert_eq!(dig_step(Some(a), 5, Some(a), 6), (Some(a), 0, true));
        // A changed target restarts, even mid-countdown.
        assert_eq!(dig_step(Some(a), 5, Some(b), 6), (Some(b), 1, false));
        // No target clears without firing.
        assert_eq!(dig_step(Some(a), 5, None, 6), (None, 0, false));
        // A one-tick need (soft block) fires on first sight.
        assert_eq!(dig_step(None, 0, Some(a), 1), (Some(a), 0, true));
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

    #[test]
    fn ghost_stage_climbs_from_zero_to_nine() {
        assert_eq!(ghost_stage(0, 187), 0);
        assert_eq!(ghost_stage(1, 187), 0);
        assert_eq!(ghost_stage(94, 187), 5);
        assert_eq!(ghost_stage(186, 187), 9);
        // The stage caps at the last crack frame, never indexes past it.
        assert_eq!(ghost_stage(187, 187), 9);
        // A single-tick need has no room to climb: it is already at the end.
        assert_eq!(ghost_stage(1, 1), 9);
        // No countdown at all never divides by zero.
        assert_eq!(ghost_stage(5, 0), 9);
    }

    #[test]
    fn ghost_shown_only_on_a_running_multi_tick_countdown() {
        assert!(!ghost_shown(0, 187), "no countdown yet");
        assert!(ghost_shown(1, 187), "the first held tick shows it");
        assert!(!ghost_shown(1, 1), "a one-tick block breaks before a ghost");
        assert!(!ghost_shown(1, 0), "no need, no ghost");
    }

    #[test]
    fn ghost_faces_are_six_inset_unit_faces_in_the_engines_order() {
        let inset = 0.002_f32;
        let lo = inset;
        let hi = 1.0 - inset;
        let faces = ghost_faces(inset);
        assert_eq!(faces.len(), 6);
        // Down and up lie on the y axis, north/south on z, west/east on x.
        const AXES: [usize; 6] = [1, 1, 2, 2, 0, 0];
        for (index, face) in faces.iter().enumerate() {
            let axis = AXES[index];
            let plane = if index % 2 == 0 { lo } else { hi };
            for corner in face {
                assert_eq!(corner[axis], plane, "face {index} corner {corner:?}");
                for other in 0..3 {
                    if other != axis {
                        assert!(
                            corner[other] == lo || corner[other] == hi,
                            "face {index} corner {corner:?} is not on the inset square"
                        );
                    }
                }
            }
            // Four distinct corners: a real quad, not a line or a point.
            for i in 0..4 {
                for j in (i + 1)..4 {
                    assert_ne!(face[i], face[j], "face {index} repeats a corner");
                }
            }
        }
    }

    #[test]
    fn ghost_scale_shrinks_with_the_stage_and_never_vanishes() {
        assert!(
            (ghost_scale(0) - 1.0).abs() < f32::EPSILON,
            "a fresh ghost is full size"
        );
        assert!(
            (ghost_scale(9) - 0.5).abs() < f32::EPSILON,
            "the last stage is half size"
        );
        let mut last = 1.0;
        for stage in 0..=9_u8 {
            let scale = ghost_scale(stage);
            assert!(scale <= last, "stage {stage} does not shrink");
            assert!(scale > 0.0, "stage {stage} vanished");
            last = scale;
        }
        // A stage past the last crack frame reads as the last frame.
        assert_eq!(ghost_scale(250), ghost_scale(9));
    }

    #[test]
    fn ghosts_to_restore_drops_only_cells_that_left_the_plane() {
        let standing = [[0, 0, 0], [1, 0, 0], [2, 0, 0]];
        let plane = [[1, 0, 0], [2, 0, 0], [3, 0, 0]];
        assert_eq!(ghosts_to_restore(&standing, &plane), vec![[0, 0, 0]]);
        assert_eq!(
            ghosts_to_restore(&standing, &standing),
            Vec::<Pos>::new(),
            "the same plane keeps every ghost"
        );
        assert_eq!(
            ghosts_to_restore(&standing, &[]),
            standing.to_vec(),
            "a cleared plane takes every ghost back"
        );
        assert_eq!(
            ghosts_to_restore(&[], &plane),
            Vec::<Pos>::new(),
            "nothing stands"
        );
    }

    #[test]
    fn state_text_parts_reads_the_canonical_form() {
        assert_eq!(
            state_text_parts("minecraft:stone"),
            Some(("minecraft:stone", Vec::new())),
            "a block with no properties is its id alone"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[axis=x]"),
            Some(("minecraft:oak_log", vec![("axis", "x")]))
        );
        assert_eq!(
            state_text_parts("minecraft:oak_stairs[facing=east,half=bottom,shape=straight]"),
            Some((
                "minecraft:oak_stairs",
                vec![
                    ("facing", "east"),
                    ("half", "bottom"),
                    ("shape", "straight")
                ]
            )),
            "every property in the text's order"
        );
        assert_eq!(
            state_text_parts("mininggadgets:renderblock"),
            Some(("mininggadgets:renderblock", Vec::new()))
        );
    }

    #[test]
    fn state_text_parts_refuses_a_malformed_text() {
        assert_eq!(state_text_parts(""), None, "no id");
        assert_eq!(state_text_parts("[axis=x]"), None, "an empty id");
        assert_eq!(
            state_text_parts("minecraft:oak_log["),
            None,
            "no closing bracket"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[axis]"),
            None,
            "no value"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[axis=]"),
            None,
            "an empty value"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[=x]"),
            None,
            "an empty name"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[axis=x,]"),
            None,
            "a trailing comma"
        );
        assert_eq!(
            state_text_parts("minecraft:oak_log[axis=x]tail"),
            None,
            "text after the bracket"
        );
    }

    #[test]
    fn ghost_edge_quads_are_twentyfour_crossed_ribbons() {
        let inset = 0.002_f32;
        let half = 0.01_f32;
        let quads = ghost_edge_quads(inset, half);
        assert_eq!(quads.len(), 24, "twelve edges, two ribbons each");
        for quad in &quads {
            // A ribbon is planar: one coordinate is equal at all four corners.
            let planar = (0..3).any(|axis| quad.iter().all(|corner| corner[axis] == quad[0][axis]));
            assert!(planar, "quad {quad:?} is not planar");
            for corner in quad {
                for value in corner {
                    assert!(
                        (inset - half..=1.0 - inset + half).contains(value),
                        "corner {corner:?} leaves the cube"
                    );
                }
            }
            for i in 0..4 {
                for j in (i + 1)..4 {
                    assert_ne!(quad[i], quad[j], "quad {quad:?} repeats a corner");
                }
            }
        }
    }

    #[test]
    fn settings_press_maps_the_size_button_and_the_toggle_squares() {
        // The Size button is [16, 28, 120, 14]: inside, and every edge
        // exclusive on the far side.
        assert_eq!(settings_press_at([86.0, 35.0]), Some(SettingsPress::Size));
        assert_eq!(settings_press_at([15.0, 35.0]), None);
        assert_eq!(settings_press_at([136.0, 35.0]), None);
        assert_eq!(settings_press_at([86.0, 42.0]), None);
        // Square i is [10 + 13 i, 74, 12, 12]: the first and the last.
        assert_eq!(settings_square_rect(0), [10.0, 74.0, 12.0, 12.0]);
        assert_eq!(settings_square_rect(8), [114.0, 74.0, 12.0, 12.0]);
        assert_eq!(
            settings_press_at([15.0, 79.0]),
            Some(SettingsPress::Toggle(0))
        );
        assert_eq!(
            settings_press_at([119.0, 79.0]),
            Some(SettingsPress::Toggle(8))
        );
        // Between the squares and below the row.
        assert_eq!(settings_press_at([22.5, 79.0]), None);
        assert_eq!(settings_press_at([15.0, 86.0]), None);
        // The Visuals button [140, 44, 72, 14] on the main page.
        assert_eq!(
            settings_press_at([176.0, 51.0]),
            Some(SettingsPress::Visuals)
        );
        assert_eq!(settings_press_at([0.0, 0.0]), None);
    }

    #[test]
    fn settings_payload_round_trips_every_press() {
        assert_eq!(settings_payload(SettingsPress::Size), "size");
        assert_eq!(settings_payload(SettingsPress::Toggle(0)), "toggle:silk");
        assert_eq!(
            settings_payload(SettingsPress::Toggle(8)),
            "toggle:efficiency_5"
        );
        let every = std::iter::once(SettingsPress::Size)
            .chain(std::iter::once(SettingsPress::Mode))
            .chain((0..TOGGLEABLE_UPGRADES.len()).map(SettingsPress::Toggle))
            .chain(std::iter::once(SettingsPress::Beam(4)));
        for press in every {
            let round = settings_press_from_payload(&settings_payload(press));
            assert_eq!(round, Some(press), "round trip of {press:?}");
        }
        assert_eq!(settings_press_from_payload("toggle:nope"), None);
        assert_eq!(settings_press_from_payload("Size"), None);
        assert_eq!(settings_press_from_payload("toggle:"), None);
        assert_eq!(settings_press_from_payload(""), None);
    }

    #[test]
    fn settings_size_press_cycles_the_range_within_the_installed_maximum() {
        let size = upgrades(&["size_1"]);
        assert_eq!(
            settings_apply(SettingsPress::Size, 1, &size),
            (3, size.clone())
        );
        assert_eq!(
            settings_apply(SettingsPress::Size, 3, &size),
            (1, size.clone())
        );
        // No size upgrade: a maximum of 1 stays 1 even from a wild value.
        assert_eq!(settings_apply(SettingsPress::Size, 1, &[]), (1, vec![]));
        assert_eq!(settings_apply(SettingsPress::Size, 5, &[]), (1, vec![]));
        // Already past the maximum: wraps to 1.
        assert_eq!(
            settings_apply(SettingsPress::Size, 5, &size),
            (1, size.clone())
        );
    }

    #[test]
    fn settings_toggle_press_flips_the_upgrade_and_clamps_the_range() {
        let fortune = upgrades(&["size_1", "fortune_1"]);
        let (range, after) = settings_apply(SettingsPress::Toggle(0), 3, &fortune);
        assert_eq!(range, 3, "size_1 keeps the range maximum at 3");
        // Pressing silk switches an active fortune off; silk itself is not
        // installed, so no silk entry is added.
        let mut expected = upgrades(&["size_1", "fortune_1"]);
        expected[1].active = false;
        assert_eq!(after, expected);
        let silk = upgrades(&["size_1", "silk"]);
        let (range, after) = settings_apply(SettingsPress::Toggle(0), 3, &silk);
        assert_eq!(range, 3);
        assert_eq!(after[1].name, "silk");
        assert!(
            !after[1].active,
            "pressing the active silk square turns it off"
        );
        // A state past the maximum clamps when the toggled list has none.
        let (range, after) = settings_apply(SettingsPress::Toggle(0), 5, &[]);
        assert_eq!(range, 1);
        assert!(after.is_empty());
    }

    #[test]
    fn settings_size_label_is_upstreams_size_text() {
        assert_eq!(settings_size_label(1), "Size: 1 x 1");
        assert_eq!(settings_size_label(3), "Size: 3 x 3");
        assert_eq!(settings_size_label(7), "Size: 7 x 7");
    }

    #[test]
    fn beam_max_range_grows_five_per_size_tier() {
        assert_eq!(beam_max_range(&[]), 5);
        assert_eq!(beam_max_range(&upgrades(&["size_1"])), 10);
        assert_eq!(beam_max_range(&upgrades(&["size_2"])), 15);
        assert_eq!(beam_max_range(&upgrades(&["size_3"])), 20);
        // An inactive size card extends nothing: the same active-only rule
        // `max_range` uses (upstream reads the tier of the installed card).
        let mut inactive = upgrades(&["size_1"]);
        inactive[0].active = false;
        assert_eq!(beam_max_range(&inactive), 5);
    }

    #[test]
    fn beam_slider_maps_track_points_to_values() {
        // Track [16, 60, 120, 10]: both ends, the middle, and off-track clamps.
        assert_eq!(beam_from_slider(16.0, 5), 1);
        assert_eq!(beam_from_slider(136.0, 5), 5);
        assert_eq!(beam_from_slider(76.0, 5), 3);
        assert_eq!(beam_from_slider(0.0, 5), 1);
        assert_eq!(beam_from_slider(1000.0, 5), 5);
        // A single-valued track is always its only value.
        assert_eq!(beam_from_slider(76.0, 1), 1);
        // A tier-1 maximum of 10 at the quarter point: 1 + round(0.25 * 9).
        assert_eq!(beam_from_slider(46.0, 10), 3);
        assert_eq!(beam_from_slider(136.0, 10), 10);
    }

    #[test]
    fn beam_slider_knob_is_the_inverse_of_the_track_mapping() {
        for max in [5, 10, 20] {
            for value in 1..=max {
                let x = beam_slider_x(value, max);
                assert_eq!(beam_from_slider(x, max), value, "value {value} of {max}");
            }
        }
        assert_eq!(beam_slider_x(1, 5), 16.0);
        assert_eq!(beam_slider_x(5, 5), 136.0);
        assert_eq!(beam_slider_x(0, 5), 16.0);
        assert_eq!(beam_slider_x(99, 5), 136.0);
        assert_eq!(beam_slider_x(99, 1), 16.0);
    }

    #[test]
    fn beam_press_hits_only_the_slider_track() {
        assert_eq!(beam_press_at([16.0, 65.0], 5), Some(1));
        assert_eq!(beam_press_at([135.0, 65.0], 5), Some(5));
        assert_eq!(beam_press_at([76.0, 60.0], 5), Some(3));
        assert_eq!(beam_press_at([76.0, 69.5], 5), Some(3));
        // The far edges are exclusive, and the rows above/below are not ours.
        assert_eq!(beam_press_at([136.0, 65.0], 5), None);
        assert_eq!(beam_press_at([15.0, 65.0], 5), None);
        assert_eq!(beam_press_at([76.0, 59.0], 5), None);
        assert_eq!(beam_press_at([76.0, 70.0], 5), None);
    }

    #[test]
    fn settings_beam_payload_round_trips() {
        assert_eq!(settings_payload(SettingsPress::Beam(3)), "beam:3");
        assert_eq!(
            settings_press_from_payload("beam:3"),
            Some(SettingsPress::Beam(3))
        );
        assert_eq!(settings_press_from_payload("beam:"), None);
        assert_eq!(settings_press_from_payload("beam:x"), None);
    }

    #[test]
    fn settings_freeze_payload_round_trips() {
        assert_eq!(settings_payload(SettingsPress::Freeze(4)), "freeze:4");
        assert_eq!(
            settings_press_from_payload("freeze:4"),
            Some(SettingsPress::Freeze(4))
        );
        assert_eq!(settings_press_from_payload("freeze:"), None);
        assert_eq!(settings_press_from_payload("freeze:x"), None);
    }

    #[test]
    fn settings_freeze_press_changes_neither_range_nor_upgrades() {
        let size = upgrades(&["size_2"]);
        assert_eq!(
            settings_apply(SettingsPress::Freeze(5), 5, &size),
            (5, size)
        );
        assert_eq!(
            settings_apply(SettingsPress::Freeze(0), 1, &[]),
            (1, Vec::new())
        );
    }

    #[test]
    fn ghost_idle_keeps_the_ten_tick_default_without_a_delay() {
        // The sweep's ten-tick regrow is the no-delay default; a freeze delay
        // is the slider's tick count, clamped to its 0..=10 range.
        assert_eq!(GHOST_IDLE_DEFAULT, 10);
        assert_eq!(ghost_idle_ticks(0), 10);
        assert_eq!(ghost_idle_ticks(5), 5);
        assert_eq!(ghost_idle_ticks(10), 10);
        assert_eq!(ghost_idle_ticks(-3), 10);
        assert_eq!(ghost_idle_ticks(99), 10);
    }

    #[test]
    fn size_modes_cycle_and_name_themselves() {
        // Upstream's nextSizeMode wraps the ordinals auto -> normal ->
        // pathway -> auto (an absent component reads auto, so the first
        // press is normal, as upstream's own special case is).
        assert_eq!(SizeMode::Auto.next(), SizeMode::Normal);
        assert_eq!(SizeMode::Normal.next(), SizeMode::Pathway);
        assert_eq!(SizeMode::Pathway.next(), SizeMode::Auto);
        assert_eq!(SizeMode::default(), SizeMode::Auto);
        for mode in [SizeMode::Auto, SizeMode::Normal, SizeMode::Pathway] {
            assert_eq!(SizeMode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(SizeMode::from_name("nope"), None);
        assert_eq!(SizeMode::Auto.name(), "auto");
        assert_eq!(SizeMode::Normal.name(), "normal");
        assert_eq!(SizeMode::Pathway.name(), "pathway");
        // The screen's labels are the jar's tooltip strings.
        assert_eq!(SizeMode::Auto.label(), "Automatic");
        assert_eq!(SizeMode::Normal.label(), "Normal Mode");
        assert_eq!(SizeMode::Pathway.label(), "2 Down (Pathways)");
    }

    #[test]
    fn mode_press_is_the_mode_rect() {
        // The Mode button is [16, 44, 120, 14], under the Size button.
        assert_eq!(SETTINGS_MODE_RECT, [16.0, 44.0, 120.0, 14.0]);
        assert_eq!(settings_press_at([70.0, 50.0]), Some(SettingsPress::Mode));
        assert_eq!(settings_press_at([15.0, 50.0]), None);
        assert_eq!(settings_press_at([136.0, 50.0]), None);
        assert_eq!(settings_press_at([70.0, 58.0]), None);
        // The beam slider starts below the Mode button: its track row is not
        // the mode's, and the mode's row is not the slider's.
        assert_eq!(SETTINGS_BEAM_SLIDER[1], 60.0);
        assert_eq!(beam_press_at([76.0, 50.0], 5), None);
        assert_eq!(settings_press_at([76.0, 65.0]), None);
    }

    #[test]
    fn mode_payload_round_trips() {
        assert_eq!(settings_payload(SettingsPress::Mode), "mode");
        assert_eq!(
            settings_press_from_payload("mode"),
            Some(SettingsPress::Mode)
        );
        assert_eq!(settings_press_from_payload("Mode"), None);
    }

    #[test]
    fn settings_mode_press_changes_neither_range_nor_upgrades() {
        let size = upgrades(&["size_2"]);
        assert_eq!(settings_apply(SettingsPress::Mode, 5, &size), (5, size));
        assert_eq!(settings_apply(SettingsPress::Mode, 1, &[]), (1, Vec::new()));
    }

    #[test]
    fn precision_press_is_the_precision_rect() {
        // The Precision button is [140, 74, 72, 12], right of the squares row.
        assert_eq!(SETTINGS_PRECISION_RECT, [140.0, 74.0, 72.0, 12.0]);
        assert_eq!(
            settings_press_at([176.0, 80.0]),
            Some(SettingsPress::Precision)
        );
        assert_eq!(
            settings_press_at([140.0, 74.0]),
            Some(SettingsPress::Precision)
        );
        // The far edges are exclusive, and the row around it is not ours.
        assert_eq!(settings_press_at([212.0, 80.0]), None);
        assert_eq!(settings_press_at([139.0, 80.0]), None);
        assert_eq!(settings_press_at([176.0, 86.0]), None);
        assert_eq!(settings_press_at([176.0, 73.0]), None);
        // It steals nothing from the squares row beside it.
        assert_eq!(
            settings_press_at([119.0, 79.0]),
            Some(SettingsPress::Toggle(8))
        );
    }

    #[test]
    fn precision_payload_round_trips() {
        assert_eq!(settings_payload(SettingsPress::Precision), "precision");
        assert_eq!(
            settings_press_from_payload("precision"),
            Some(SettingsPress::Precision)
        );
        assert_eq!(settings_press_from_payload("Precision"), None);
        assert_eq!(settings_press_from_payload("precision:1"), None);
    }

    #[test]
    fn settings_precision_press_changes_neither_range_nor_upgrades() {
        let size = upgrades(&["size_2"]);
        assert_eq!(
            settings_apply(SettingsPress::Precision, 5, &size),
            (5, size)
        );
        assert_eq!(
            settings_apply(SettingsPress::Precision, 1, &[]),
            (1, Vec::new())
        );
    }

    #[test]
    fn precision_label_names_the_flag() {
        assert_eq!(settings_precision_label(true), "Precision: on");
        assert_eq!(settings_precision_label(false), "Precision: off");
    }

    #[test]
    fn a_fired_plane_stops_the_held_use_only_with_precision() {
        // Upstream stops using the item when a block's countdown fires with
        // precision on; without precision the held use continues.
        assert!(!precision_stops(false, true));
        assert!(!precision_stops(true, false));
        assert!(precision_stops(true, true));
    }

    #[test]
    fn a_block_click_fires_only_at_the_block_the_beam_reaches() {
        // Upstream ray-casts the beam range on every use tick before it
        // collects (MiningGadget.java:422-427), so a click on a block the
        // shortened beam does not reach does nothing: the game's own click
        // (block reach) is only the trigger.
        let clicked = [202, 101, 0];
        assert_eq!(
            beam_click_target(clicked, Some((clicked, [-1, 0, 0]))),
            Some((clicked, [-1, 0, 0])),
            "the clipped ray lands on the clicked block"
        );
        assert_eq!(
            beam_click_target(clicked, Some(([203, 101, 0], [1, 0, 0]))),
            None,
            "a different block on the ray is not the click"
        );
        assert_eq!(
            beam_click_target(clicked, None),
            None,
            "a beam shorter than the block's distance misses"
        );
    }

    #[test]
    fn colour_channels_pack_and_unpack() {
        assert_eq!(colour_channel(0x123456, 0), 0x12);
        assert_eq!(colour_channel(0x123456, 1), 0x34);
        assert_eq!(colour_channel(0x123456, 2), 0x56);
        assert_eq!(colour_channel(0x123456, 9), 0, "an unknown channel reads 0");
        assert_eq!(with_colour_channel(0x123456, 1, 0xAB), 0x12AB56);
        assert_eq!(
            with_colour_channel(0x123456, 0, 300),
            0xFF3456,
            "clamped high"
        );
        assert_eq!(
            with_colour_channel(0x123456, 2, -5),
            0x123400,
            "clamped low"
        );
        assert_eq!(colour_argb(0xFF0000), 0xFFFF0000);
        assert_eq!(colour_argb(0x00FF00), 0xFF00FF00);
        assert_eq!(colour_argb(LASER_OUTER_DEFAULT), 0xFFFF0000);
        assert_eq!(colour_argb(LASER_INNER_DEFAULT), 0xFFFFFFFF);
    }

    #[test]
    fn visual_sliders_map_to_the_outer_and_inner_colours() {
        let (outer, inner) = (0x112233, 0x445566);
        for channel in 0..3 {
            assert_eq!(
                visual_value(channel, outer, inner),
                colour_channel(outer, channel)
            );
            assert_eq!(
                visual_value(channel + 3, outer, inner),
                colour_channel(inner, channel)
            );
        }
        assert_eq!(visual_with(0, outer, inner, 0xAA), (0xAA2233, inner));
        assert_eq!(visual_with(4, outer, inner, 0xBB), (outer, 0x44BB66));
        // A hand-crafted payload index past the last slider clamps to the last.
        assert_eq!(visual_with(9, outer, inner, 0xCC), (outer, 0x4455CC));
    }

    #[test]
    fn visual_slider_positions_round_trip() {
        for index in 0..6 {
            let [x0, _, width, _] = visual_slider(index);
            assert_eq!(visual_from_slider(index, x0), 0, "index {index} left end");
            assert_eq!(
                visual_from_slider(index, x0 + width),
                255,
                "index {index} right end"
            );
            for value in [0, 1, 64, 128, 200, 255] {
                let x = visual_slider_x(index, value);
                assert_eq!(
                    visual_from_slider(index, x),
                    value,
                    "index {index} at {value}"
                );
            }
        }
    }

    #[test]
    fn visual_press_maps_sliders_break_and_back() {
        for index in 0..6 {
            let [x, y, width, height] = visual_slider(index);
            assert_eq!(
                visual_press_at([x, y + height / 2.0]),
                Some(VisualPress::Slider(index, 0))
            );
            assert_eq!(
                visual_press_at([x + width, y + height / 2.0]),
                Some(VisualPress::Slider(index, 255))
            );
        }
        let [bx, by, bw, bh] = VISUALS_BREAK_RECT;
        assert_eq!(
            visual_press_at([bx + bw / 2.0, by + bh / 2.0]),
            Some(VisualPress::BreakType)
        );
        let [kx, ky, kw, kh] = VISUALS_BACK_RECT;
        assert_eq!(
            visual_press_at([kx + kw / 2.0, ky + kh / 2.0]),
            Some(VisualPress::Back)
        );
        assert_eq!(visual_press_at([0.0, 0.0]), None);
    }

    #[test]
    fn visual_payload_round_trips() {
        for index in 0..6 {
            let press = VisualPress::Slider(index, 128);
            let text = visual_payload(press).expect("a slider sends");
            assert_eq!(text, format!("color:{index}:128"));
            assert_eq!(visual_press_from_payload(&text), Some(press));
        }
        assert_eq!(
            visual_payload(VisualPress::BreakType).as_deref(),
            Some("breaktype")
        );
        assert_eq!(
            visual_press_from_payload("breaktype"),
            Some(VisualPress::BreakType)
        );
        assert_eq!(
            visual_payload(VisualPress::Back),
            None,
            "the back button is client-only"
        );
        assert_eq!(visual_press_from_payload("back"), None);
        assert_eq!(visual_press_from_payload("color:7:1"), None, "no slider 7");
        assert_eq!(
            visual_press_from_payload("color:1:300"),
            None,
            "out of range"
        );
    }

    #[test]
    fn break_style_reads_zero_as_shrink_and_one_as_fade() {
        assert_eq!(break_style(0), BreakStyle::Shrink);
        assert_eq!(break_style(1), BreakStyle::Fade);
        assert_eq!(break_style(99), BreakStyle::Fade, "anything but 0 fades");
        assert_eq!(break_style_int(BreakStyle::Shrink), 0);
        assert_eq!(break_style_int(BreakStyle::Fade), 1);
        assert_eq!(break_style_label(BreakStyle::Shrink), "shrink");
        assert_eq!(break_style_label(BreakStyle::Fade), "fade");
        assert!(
            (ghost_scale_styled(BreakStyle::Shrink, 9) - ghost_scale(9)).abs() < f32::EPSILON,
            "shrink keeps the stage scale"
        );
        assert!(
            (ghost_scale_styled(BreakStyle::Fade, 9) - 1.0).abs() < f32::EPSILON,
            "fade keeps the full size"
        );
        assert!(
            (ghost_overlay_dim(BreakStyle::Shrink, 9) - 1.0).abs() < f32::EPSILON,
            "shrink keeps the overlay"
        );
        assert!(
            ghost_overlay_dim(BreakStyle::Fade, 9) < ghost_overlay_dim(BreakStyle::Fade, 0),
            "fade dims with the stage"
        );
    }
}

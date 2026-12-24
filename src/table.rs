//! The Modification Table's glue: its block entity (one gadget slot), its
//! menu screen layout, the slot-0 gadget rule and the shift-click insert.
//!
//! The insert/extract rules themselves live in [`crate::runtime`] (the same
//! `apply_insert`/`apply_extract` the table commands proved in 0.2.8); this
//! file only binds them to the menu: a shift-clicked upgrade card from the
//! player's side installs into the gadget in slot 0 and is consumed, as
//! upstream's `quickMoveStack` + `insertButton` do. The screen's Extract
//! button removes the selected card (or the most recently installed upgrade
//! when no card is selected) through the same `apply_extract` the
//! `table extract` command uses (upstream clicks a named card icon to send
//! `PacketExtractUpgrade`).

use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent,
    BlockEntityTypeKey, BlockPart, ClientHost, Compound, DrawContext, Flow, Host, Identifier,
    ItemStack, LevelSide, MenuButtonEvent, MenuPart, MenuQuickMoveEvent, MenuSlotRulesEvent,
    ModBlockEntityView, ModContainer, Registrar, Screen, ScreenClickEvent, ScreenDrawEvent,
    ScreenEvent, ServerHost,
};

use crate::gadget::{
    GADGETS, apply_energy, custom_data_of, energy_of, is_gadget, read_filters, read_range,
    read_upgrades, read_whitelist, resolve_item_key, write_custom_data, write_filters, write_range,
    write_upgrades, write_whitelist,
};
use crate::runtime::{
    CARD_COUNT_SLOT, CARD_SLOTS, CLEAR_BUTTON_ID, CLEAR_BUTTON_RECT, EXTRACT_BUTTON_ID,
    EXTRACT_BUTTON_RECT, GHOST_MAX_STACK, GHOST_SLOTS, SIZE_BUTTON_ID, SIZE_BUTTON_RECT,
    TABLE_MENU, TABLE_SLOTS, TOGGLE_BUTTON_ID, TOGGLE_BUTTON_RECT, TOGGLE_SQUARE_BASE,
    TOGGLEABLE_UPGRADES, apply_extract, apply_insert, card_at, card_rect, clamp_range,
    energy_after_extract, energy_after_insert, extract_button_id, extract_card_index,
    extract_target_at, ghost_filter_ids, ghost_slots_from_filters, max_range, menu_slot_accepts,
    next_mining_range, quick_move_insert, table_button_at, toggle_square_rect, toggle_upgrade,
    upgrade_card_count, upgrade_toggle_state,
};

/// The block entity type's path, in this mod's namespace.
pub(crate) const TABLE_TYPE: &str = "modificationtable";

/// The card square selected on the table screen, `-1` for none. Client-side
/// only: the Extract press sends the index as its menu button id, and the
/// server validates it against the gadget's current list.
static SELECTED_CARD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// The block entity type declared for the table, built in `Hooks::register`.
pub(crate) fn declare(registrar: &mut dyn Registrar) -> BlockEntityTypeKey {
    registrar
        .block_entity_type(TABLE_TYPE)
        .blocks(&[TABLE_TYPE])
        .build()
}

/// The table's container: one gadget slot every face reaches, with the
/// table's menu. Upstream's handler admits only a Mining Gadget in slot 0
/// (`ModificationTableHandler.isItemValid`); the menu's slot rules enforce
/// the same for hand placement.
pub(crate) fn container() -> ModContainer {
    ModContainer {
        slots: TABLE_SLOTS,
        faces: std::array::from_fn(|_| vec![0]),
        inputs: vec![0],
        outputs: vec![0],
        menu: Some(TABLE_MENU.to_owned()),
    }
}

/// The table's menu screen: the filter ghost grid (9x3 plus 3), the gadget
/// slot under it and the inventory in a taller plain panel. Procedural
/// only (no jar GUI texture is drawn; the engine's slot frames and labels
/// render it).
pub(crate) fn menu() -> Screen {
    let mut slots = vec![Some([80.0, 92.0])];
    for row in 0..3 {
        for col in 0..9 {
            slots.push(Some([8.0 + 18.0 * col as f32, 18.0 + 18.0 * row as f32]));
        }
    }
    for col in 0..3 {
        slots.push(Some([8.0 + 18.0 * col as f32, 72.0]));
    }
    debug_assert_eq!(slots.len(), TABLE_SLOTS);
    Screen {
        width: 176.0,
        height: 278.0,
        slots,
        inventory_y: 196.0,
        inventory_x: 8.0,
        own_labels: false,
        own_background: false,
        ..Screen::default()
    }
}

/// The table's block entity Part: its slots are its whole state, so it
/// saves nothing of its own.
pub(crate) struct TablePart;

#[mod_api::horizon_part]
impl BlockPart for TablePart {}

#[mod_api::horizon_part]
impl BlockEntityPart for TablePart {
    /// `EntityBlock.newBlockEntity`: the items are the payload the engine
    /// persists for the container slots.
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    /// The table's one-slot layout on an open menu.
    fn screen(&self, _host: &dyn Host, _event: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(menu())
    }

    /// A shift-clicked upgrade card from the player's side installs into
    /// the gadget in slot 0 and is consumed (upstream's quickMoveStack +
    /// insertButton); anything else keeps the game's own routing.
    fn menu_quick_move(
        &self,
        host: &mut dyn ServerHost,
        event: &mut MenuQuickMoveEvent<'_>,
    ) -> Flow {
        let item_id = event.stack.item().id(&*host);
        let Some(name) = quick_move_insert(event.container_slots, event.slot, &item_id) else {
            return Flow::Continue;
        };
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return Flow::Continue;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return Flow::Continue;
        }
        let data = custom_data_of(&gadget);
        let upgrades = read_upgrades(&data);
        let Ok(next) = apply_insert(&upgrades, &name) else {
            return Flow::Continue;
        };
        // Consume one card off the clicked stack. `set_count(0)` is
        // refused (the count is nonzero by construction) and `ItemStack`
        // has no empty sentinel, so shrink an owned clone: a partial
        // stack keeps its remainder, a one-card stack leaves an air
        // stack, which the slot reads as empty (hosted run 49549304428:
        // the count-1 guard refused every one-card insert).
        match event.stack.clone().shrink(1) {
            Some(rest) => *event.stack = rest,
            None => {
                let Some(air) = Identifier::parse("minecraft:air")
                    .ok()
                    .and_then(|id| host.item_key(&id))
                else {
                    return Flow::Continue;
                };
                *event.stack = ItemStack::of(air);
            }
        }
        let range = clamp_range(read_range(&data).min(max_range(&next)));
        let energy = energy_after_insert(&name, &next, energy_of(&data));
        let mut updated = data;
        write_upgrades(&mut updated, &next);
        write_range(&mut updated, range);
        apply_energy(&mut updated, energy);
        write_custom_data(&mut gadget, updated);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
        Flow::Cancel
    }

    /// Draw the screen's button row under the gadget slot: Clear, Extract
    /// and the filter-mode toggle. Procedural fills and text only (no jar
    /// GUI texture).
    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let [ox, oy] = event.origin;
        let draw: &mut dyn DrawContext = &mut *event.draw;
        for (rect, label) in [
            (CLEAR_BUTTON_RECT, "Clear"),
            (EXTRACT_BUTTON_RECT, "Extract"),
            (TOGGLE_BUTTON_RECT, "Mode"),
            (SIZE_BUTTON_RECT, "Size"),
        ] {
            let [x, y, width, height] = rect;
            let at = [ox + x, oy + y, width, height];
            draw.fill(at, 0xFF2B2B2B);
            draw.fill(
                [at[0] + 1.0, at[1] + 1.0, width - 2.0, height - 2.0],
                0xFF6E6E6E,
            );
            draw.text(label, [at[0] + 6.0, at[1] + 2.0], 0xFFFFFFFF, false);
        }
        // Upgrade toggle squares: absent is a bare frame, installed but
        // inactive grey, active bright (states ride the BE data slots,
        // written by the tick sync).
        for (index, _) in TOGGLEABLE_UPGRADES.iter().enumerate() {
            let [x, y, width, height] = toggle_square_rect(index);
            let at = [ox + x, oy + y, width, height];
            draw.fill(at, 0xFF2B2B2B);
            match event.data.get(1 + index).copied().unwrap_or(0) {
                2 => draw.fill(
                    [at[0] + 1.0, at[1] + 1.0, width - 2.0, height - 2.0],
                    0xFFFFD25A,
                ),
                1 => draw.fill(
                    [at[0] + 1.0, at[1] + 1.0, width - 2.0, height - 2.0],
                    0xFF8A8A8A,
                ),
                _ => {}
            }
        }
        // Installed upgrade cards: one numbered square per card, the
        // selected one bright. The count rides the tick sync's data slot
        // (a screen draw has no access to the gadget stack).
        let count = upgrade_card_count(event.data).min(CARD_SLOTS);
        let selected = SELECTED_CARD.load(std::sync::atomic::Ordering::Relaxed);
        for index in 0..count {
            let [x, y, width, height] = card_rect(index);
            let at = [ox + x, oy + y, width, height];
            draw.fill(at, 0xFF2B2B2B);
            let bright = selected == i32::try_from(index).unwrap_or(-1);
            draw.fill(
                [at[0] + 1.0, at[1] + 1.0, width - 2.0, height - 2.0],
                if bright { 0xFFFFD25A } else { 0xFF6E6E6E },
            );
            draw.text(
                &(index + 1).to_string(),
                [at[0] + 3.0, at[1] + 2.0],
                0xFF000000,
                false,
            );
        }
    }

    /// A press on a drawn button becomes its menu button id, sent to the
    /// server as upstream's button packets would be. A press on an installed
    /// card's square selects it (or deselects it) locally instead; the next
    /// Extract press carries the selection as the id `EXTRACT_CARD_BASE + i`.
    fn screen_click(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenClickEvent<'_>,
    ) -> Option<i32> {
        if let Some(index) = card_at(event.at, upgrade_card_count(event.data)) {
            let pressed = i32::try_from(index).unwrap_or(-1);
            let current = SELECTED_CARD.load(std::sync::atomic::Ordering::Relaxed);
            let next = if current == pressed { -1 } else { pressed };
            SELECTED_CARD.store(next, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        let id = table_button_at(event.at)?;
        if id == EXTRACT_BUTTON_ID {
            let selected = SELECTED_CARD.swap(-1, std::sync::atomic::Ordering::Relaxed);
            return Some(extract_button_id(usize::try_from(selected).ok()));
        }
        Some(id)
    }

    /// The table ticks so the ghost slots and the slot-0 gadget's filter
    /// component stay one another's truth (see `sync_filter_ghosts`).
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        sync_filter_ghosts(host, &mut event.entity);
    }

    /// The server half of a button-row press. Extract removes the selected
    /// card, or the most recently installed upgrade when no card is
    /// selected, from the gadget in slot 0 and gives its card to the clicking
    /// player (upstream's `extractButton` through `PacketExtractUpgrade`).
    /// Mode flips the gadget's whitelist flag (upstream's
    /// `ToggleFiltersPayload`). Clear empties the ghost slots and the
    /// gadget's filter list. An empty slot, a non-gadget or an upgrade-free
    /// gadget changes nothing.
    fn menu_button(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        if let Some(index) = extract_card_index(event.context.id) {
            self.extract_pressed(host, event, Some(index));
            return;
        }
        match event.context.id {
            EXTRACT_BUTTON_ID => self.extract_pressed(host, event, None),
            TOGGLE_BUTTON_ID => self.toggle_pressed(host, event),
            CLEAR_BUTTON_ID => self.clear_pressed(host, event),
            SIZE_BUTTON_ID => self.size_pressed(host, event),
            id if (TOGGLE_SQUARE_BASE..TOGGLE_SQUARE_BASE + 9).contains(&id) => {
                self.toggle_square_pressed(host, event, id)
            }
            _ => {}
        }
    }
}

/// The button-row actions, as inherent methods: the part macro only
/// allows trait hooks inside the `BlockEntityPart` impl above.
impl TablePart {
    fn extract_pressed(
        &self,
        host: &mut dyn ServerHost,
        event: &mut MenuButtonEvent<'_>,
        selected: Option<usize>,
    ) {
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return;
        }
        let data = custom_data_of(&gadget);
        let upgrades = read_upgrades(&data);
        let Some(name) = extract_target_at(&upgrades, selected) else {
            return;
        };
        let Ok(next) = apply_extract(&upgrades, &name) else {
            return;
        };
        let range = clamp_range(read_range(&data).min(max_range(&next)));
        let energy = energy_after_extract(&next, energy_of(&data));
        let mut updated = data;
        write_upgrades(&mut updated, &next);
        write_range(&mut updated, range);
        apply_energy(&mut updated, energy);
        write_custom_data(&mut gadget, updated);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
        let card_id = format!("mininggadgets:upgrade_{name}");
        if let (Some(key), Some(player)) = (
            resolve_item_key(host, &card_id),
            host.player(event.context.player),
        ) {
            let _ = player.give_stack(host, ItemStack::of(key));
        }
    }

    fn toggle_pressed(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return;
        }
        let mut data = custom_data_of(&gadget);
        let whitelist = !read_whitelist(&data);
        write_whitelist(&mut data, whitelist);
        write_custom_data(&mut gadget, data);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
    }

    fn size_pressed(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return;
        }
        let mut data = custom_data_of(&gadget);
        let upgrades = read_upgrades(&data);
        let next_range = next_mining_range(read_range(&data), max_range(&upgrades));
        write_range(&mut data, next_range);
        write_custom_data(&mut gadget, data);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
    }

    fn toggle_square_pressed(
        &self,
        host: &mut dyn ServerHost,
        event: &mut MenuButtonEvent<'_>,
        id: i32,
    ) {
        let Ok(index) = usize::try_from(id - TOGGLE_SQUARE_BASE) else {
            return;
        };
        let Some(name) = TOGGLEABLE_UPGRADES.get(index) else {
            return;
        };
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return;
        }
        let data = custom_data_of(&gadget);
        let next = toggle_upgrade(&read_upgrades(&data), name);
        let range = clamp_range(read_range(&data).min(max_range(&next)));
        let mut updated = data;
        write_upgrades(&mut updated, &next);
        write_range(&mut updated, range);
        write_custom_data(&mut gadget, updated);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
    }

    fn clear_pressed(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let Some(mut gadget) = event.entity.items.first().and_then(|slot| slot.clone()) else {
            return;
        };
        if !is_gadget(&gadget.item().id(&*host)) {
            return;
        }
        ensure_table_slots(&mut event.entity);
        for slot in event.entity.items.iter_mut().skip(1) {
            *slot = None;
        }
        let mut data = custom_data_of(&gadget);
        write_filters(&mut data, &[]);
        write_custom_data(&mut gadget, data);
        if let Some(slot) = event.entity.items.first_mut() {
            *slot = Some(gadget);
        }
    }
}

/// Grow the entity's slot/data vectors to the table's fixed shape (an
/// entity saved by the 1-slot layout, or a fresh one, meets the tick
/// sync at full width).
fn ensure_table_slots(entity: &mut ModBlockEntityView<'_>) {
    if entity.items.len() < TABLE_SLOTS {
        entity.items.resize(TABLE_SLOTS, None);
    }
    if entity.data.len() < CARD_COUNT_SLOT + 1 {
        entity.data.resize(CARD_COUNT_SLOT + 1, 0);
    }
}

/// Keep the ghost slots and the slot-0 gadget's filter component equal,
/// in the direction the data has moved:
///
/// - no gadget in slot 0: the ghosts clear with it (flag reset), so the
///   next gadget starts from its own component;
/// - gadget just arrived (flag 0): ghosts fill from its component;
/// - steady state (flag 1): the component follows the ghosts, written
///   only when they differ, so an idle table writes nothing per tick.
///
/// Upstream writes through on every ghost click; the pin has no
/// block-entity-scoped click hook, so the tick is the sync point and the
/// lag is under a tick. `data[0]` is the synchronised flag.
fn sync_filter_ghosts(host: &mut dyn ServerHost, entity: &mut ModBlockEntityView<'_>) {
    ensure_table_slots(entity);
    let gadget = entity.items[0].clone();
    let gadget = gadget.filter(|stack| is_gadget(&stack.item().id(&*host)));
    let Some(gadget) = gadget else {
        if entity.data[0] != 0 || entity.items.iter().skip(1).any(|slot| slot.is_some()) {
            for slot in entity.items.iter_mut().skip(1) {
                *slot = None;
            }
            entity.data[0] = 0;
            for state in entity.data.iter_mut().skip(1) {
                *state = 0;
            }
        }
        return;
    };
    // Toggle-square states ride data[1..]: written whenever they differ,
    // in both sync directions below. data[CARD_COUNT_SLOT] is the card row's
    // count (the draw and hit-test read it).
    let gadget_upgrades = read_upgrades(&custom_data_of(&gadget));
    let states: Vec<i32> = TOGGLEABLE_UPGRADES
        .iter()
        .map(|name| upgrade_toggle_state(&gadget_upgrades, name))
        .collect();
    if entity.data.get(1..10) != Some(states.as_slice()) {
        entity.data[1..10].copy_from_slice(&states);
    }
    entity.data[CARD_COUNT_SLOT] = i32::try_from(gadget_upgrades.len()).unwrap_or(i32::MAX);
    if entity.data[0] == 0 {
        // An occupied ghost wins over initialisation: adopting the
        // ghosts as authoritative is the steady state's job next tick.
        if entity.items.iter().skip(1).any(|slot| slot.is_some()) {
            entity.data[0] = 1;
            return;
        }
        let filters = read_filters(&custom_data_of(&gadget));
        for (index, slot_id) in ghost_slots_from_filters(&filters).iter().enumerate() {
            entity.items[1 + index] = slot_id
                .as_ref()
                .and_then(|id| resolve_item_key(host, id))
                .map(ItemStack::of);
        }
        entity.data[0] = 1;
        return;
    }
    let ghosts: Vec<Option<String>> = entity.items[1..]
        .iter()
        .map(|slot| slot.as_ref().map(|stack| stack.item().id(&*host)))
        .collect();
    let ids = ghost_filter_ids(&ghosts);
    let data = custom_data_of(&gadget);
    if ids != read_filters(&data) {
        // The break-time matcher reads only the session key cache (the
        // level host resolves no item ids); a screen-written filter must
        // enter it here, as `filter add` does at command time, or the
        // first void break after a screen edit drops instead of voiding.
        for id in &ids {
            let _ = resolve_item_key(host, id);
        }
        let mut updated = data;
        write_filters(&mut updated, &ids);
        let mut gadget = gadget;
        write_custom_data(&mut gadget, updated);
        entity.items[0] = Some(gadget);
    }
}

/// The table block's click Part: neither use route claims the click, so
/// the engine falls through to the block's own use and opens the
/// container menu (the disenchanting_table `ClickPart` pattern at this
/// pin). Without a registered `BlockPart` for the block, the menu never
/// opened in game (hosted runs 49532495977/49542074775: screen=playing).
pub(crate) struct TableClickPart;

#[mod_api::horizon_part]
impl BlockPart for TableClickPart {
    fn use_item_on(
        &self,
        _host: &mut dyn ServerHost,
        _event: &mut mod_api::UseItemOnEvent<'_>,
    ) -> Option<mod_api::InteractionResult> {
        None
    }

    fn use_without_item(
        &self,
        _host: &mut dyn ServerHost,
        _event: &mut mod_api::UseWithoutItemEvent<'_>,
    ) -> Option<mod_api::InteractionResult> {
        None
    }
}

/// The table menu's slot rules: slot 0 takes gadgets only, the ghost
/// slots take anything but a gadget one at a time. (Upstream's ghosts
/// also refuse pickup; at this pin the refusal is consulted while
/// planning the placement click itself and the ghost never fills —
/// measured in game, run 49566725696 — so pickups stay allowed here
/// and taking a ghost back out simply clears it through the tick sync,
/// the same end state as upstream's empty-carried ghost click.)
pub(crate) struct MenuRulesPart;

#[mod_api::horizon_part]
impl MenuPart for MenuRulesPart {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        let item_is_gadget = GADGETS.contains(&event.stack.item().id(host).as_str());
        if let Some(accepts) = menu_slot_accepts(event.menu, event.slot, item_is_gadget) {
            event.may_place = accepts;
            if (1..=GHOST_SLOTS).contains(&event.slot) {
                event.max_stack = GHOST_MAX_STACK;
            }
        }
    }
}

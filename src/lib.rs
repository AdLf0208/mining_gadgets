//! Mining Gadgets for Horizon — slice 1, the laser and its FE.
//!
//! One flat SDK package (mod API 0.2): the three gadget tiers and the 24 upgrade
//! cards are the carried `assets/` and `data/` here, and the behaviour is the
//! one `impl Hooks` below. The rules themselves live in [`runtime`],
//! byte-identical to the retired `.hnmod` bundle's `runtime.rs`; [`gadget`] is
//! the glue.
//!
//! What the retired bundle expressed as seven injected helpers is here three
//! shapes: a held gadget's right click and its air use are typed hooks and an
//! **item Part** (`Gadget`), its FE buffer is a declared `ITEM_ENERGY`
//! capability ([`gadget::GadgetEnergy`]), and `/mininggadgets` is the typed
//! `register_commands`/`run_mod_command` pair. Its `embedded-content` helper has
//! no successor: one `.hmod` carries the content and the code, which is what
//! that helper existed to work around.
mod gadget;
mod ghost;
mod table;

pub mod runtime;

use mod_api::{
    self, BlockDropsEvent, ClientHost, Command, CommandArgumentValue, CommandSource,
    ComponentTypesEvent, Flow, Hand, Hooks, HostSide, InteractionResult, ItemPart, LevelHost,
    RegisterCommandsEvent, Registrar, RegistrationContext, RightClickBlockEvent,
    RunModCommandEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenRenderPostEvent, ServerHost, ServerTickEvent,
    SubmitCustomGeometryEvent, Text, TooltipEvent, UseItemEvent, WorldDepth,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the gadget: the three tiers' item Part (the air use and the
    /// tooltip) and their item energy capability.
    ///
    /// The retired bundle answered `item_energy_buffer` out of a shared output for
    /// every item the game asked about; a declaration is keyed by the item, so a
    /// foreign item cannot be given a buffer by mistake.
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        let mut keys = Vec::with_capacity(gadget::GADGETS.len());
        for id in gadget::GADGETS {
            // Bind the key first: `item_part(registrar.item_key(..), ..)` is two
            // mutable borrows of the registrar (trap 15).
            let key = registrar.item_key(id);
            keys.push(key);
            registrar.item_part(key, Gadget);
        }
        // The magnet route in `block_drops` recognises the gadget tool by key:
        // that hook's level host answers no item-id reads.
        gadget::remember_gadget_keys(keys);
        // The Modification Table: a one-slot (gadget) container block with
        // its menu. The type is declared before the Part attaches to it,
        // and a refusal is reported rather than ignored (disenchanting_table
        // pattern at this pin).
        let block = registrar.block_key("mininggadgets:modificationtable");
        registrar.block_container(&block, table::container());
        // The table is declared from the barrel, whose `facing` property turns
        // its model: the container's faces are written for north and read
        // turned with each state.
        registrar.block_container_facing(&block, "facing");
        let kind = table::declare(registrar);
        if let Err(error) = registrar.block_entity_part(&kind, table::TablePart) {
            context.refuse(&error.to_string());
        }
        registrar.block_part(block, table::TableClickPart);
        registrar.menu_part(crate::runtime::TABLE_MENU, table::MenuRulesPart);
        // The renderblock ghost: the stand-in block entity the held
        // countdown leaves over its cell (its draw, payload and regrow).
        let ghost_kind = ghost::declare(registrar);
        if let Err(error) = registrar.block_entity_part(&ghost_kind, ghost::GhostPart) {
            context.refuse(&error.to_string());
        }
        for id in gadget::GADGETS {
            registrar.item_capability(&mod_api::ITEM_ENERGY, id, |_, place| {
                Some(Box::new(gadget::GadgetEnergy::new(place.clone())))
            });
        }
        // The settings screen's press channel: the client queues a press,
        // the server applies it to the held gadget.
        gadget::register_settings_channel(registrar);
    }

    /// The component ids the gadget's own data model names, registered before
    /// content loads, as the retired `component_types` hook did.
    fn component_types(&self, _context: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.types.push(gadget::UPGRADES.to_owned());
        event.types.push(gadget::RANGE.to_owned());
        event.types.push(gadget::BEAM_RANGE.to_owned());
        event.types.push(gadget::PRECISION.to_owned());
        event.types.push(gadget::FREEZE_DELAY.to_owned());
        event.types.push(gadget::COLOR_OUTER.to_owned());
        event.types.push(gadget::COLOR_INNER.to_owned());
        event.types.push(gadget::BREAK_TYPE.to_owned());
    }

    /// A right click with a held gadget: the laser fires at the aimed face and the
    /// click is consumed before the block's own use.
    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        gadget::right_click(host, event)
    }

    /// A magnet gadget's broken blocks route their drops to the firing player
    /// (queued here, given on the next server tick: this hook runs inside a
    /// level write and writes nothing).
    fn block_drops(&self, _level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        gadget::on_block_drops(event);
        Flow::Continue
    }

    /// Give the magnet-routed drops queued by `block_drops` to their players,
    /// and age the renderblock ghosts (one left idle regrows).
    fn server_tick(&self, host: &mut dyn ServerHost, _event: &mut ServerTickEvent<'_>) {
        gadget::drain_magnet(host);
        gadget::sweep_ghosts(host);
    }

    /// The laser beam: while a gadget is held and the crosshair rests
    /// on a block within beam range, draw the outer (red) and core
    /// (white) quads from the muzzle to that face (upstream's default
    /// laser colours). Gated on aim, not on the use tick: the client
    /// in-use state does not survive the harness's serialized hold
    /// (measured run 49637684562: held=false in every trace sample
    /// during a background hold) — recorded deviation, the held-use
    /// mechanics themselves are proven server-side in phase X.
    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        let held_stack = [Hand::Main, Hand::Off]
            .into_iter()
            .find_map(|hand| host.local_held_stack(hand));
        let held_id = held_stack.as_ref().map(|stack| stack.item().id(&*host));
        let held = held_id.as_ref().is_some_and(|id| gadget::is_gadget(id));
        // The beam's length is the gadget's beam range (the settings slider's
        // component), upstream's `MiningProperties.getBeamRange` read by its
        // laser renderer.
        let beam = held_stack
            .as_ref()
            .map(|stack| gadget::read_beam_range(&gadget::custom_data_of(stack)))
            .unwrap_or(runtime::MIN_BEAM_RANGE);
        // The laser colours are the gadget's own (the visuals page edits
        // them), upstream's defaults when unset.
        let (outer_colour, inner_colour) = held_stack
            .as_ref()
            .map(|stack| gadget::read_colours(&gadget::custom_data_of(stack)))
            .unwrap_or((runtime::LASER_OUTER_DEFAULT, runtime::LASER_INNER_DEFAULT));
        let player = host.local_player();
        let camera_entity = host.camera_entity();
        let pick_with = |entity: mod_api::EntityRef| {
            entity
                .pick(&*host, f64::from(beam))
                .filter(|hit| !hit.miss)
                .map(|hit| (hit.block, gadget::face_vector(hit.face)))
        };
        let hit = player
            .and_then(|player| pick_with(player.entity()))
            .or_else(|| camera_entity.and_then(pick_with));
        let end = runtime::beam_target(held, hit);
        let trace = std::env::var_os("MG_BEAM_TRACE").is_some() && event.view.game_time % 20 == 0;
        if trace {
            use std::io::Write as _;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("/tmp/opencode/mg-beam-trace.log")
            {
                let _ = writeln!(
                    file,
                    "[mg-beam] held={held} held_id={held_id:?} player={} camera={} hit={hit:?} end={end:?} eye={:?}",
                    player.is_some(),
                    camera_entity.is_some(),
                    event.view.camera,
                );
            }
        }
        let Some(end) = end else {
            return;
        };
        let eye = event.view.camera;
        let Some(camera) = host.camera() else {
            return;
        };
        let (forward, right, up) = runtime::view_axes(camera.yaw, camera.pitch);
        // Muzzle point: a touch forward, right and down from the eye, as
        // upstream shifts its laser origin toward the gadget in hand.
        let step = |base: [f64; 3], axis: [f64; 3], amount: f64| {
            [
                base[0] + amount * axis[0],
                base[1] + amount * axis[1],
                base[2] + amount * axis[2],
            ]
        };
        let muzzle = step(step(step(eye, forward, 0.3), right, 0.12), up, -0.12);
        let quad = |axis: [f64; 3], half: f64, color: u32| {
            mod_api::WorldQuad::new(
                runtime::beam_quad_corners(muzzle, end, axis, half),
                color,
                WorldDepth::ThroughWalls,
            )
        };
        // Crossed ribbons (right-wide and up-wide) in the outer colour
        // with a half-width white core pair: upstream's additive glow +
        // main + core quads are three ribbons around the same axis.
        // ThroughWalls because the endpoint sits exactly on the hit
        // face; the segment still ends at the nearest-hit face, so
        // nothing behind a wall can be aimed at or drawn to.
        let drawn = event.draw.quads(&[
            quad(
                right,
                runtime::BEAM_HALF_WIDTH,
                runtime::colour_argb(outer_colour),
            ),
            quad(
                up,
                runtime::BEAM_HALF_WIDTH,
                runtime::colour_argb(outer_colour),
            ),
            quad(
                right,
                runtime::BEAM_HALF_WIDTH / 2.0,
                runtime::colour_argb(inner_colour),
            ),
            quad(
                up,
                runtime::BEAM_HALF_WIDTH / 2.0,
                runtime::colour_argb(inner_colour),
            ),
        ]);
        if trace {
            use std::io::Write as _;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("/tmp/opencode/mg-beam-trace.log")
            {
                let _ = writeln!(file, "[mg-beam] lines result: {drawn:?}");
            }
        }
    }

    /// The settings screen, drawn while it is the open mod screen.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        gadget::settings_render(host, event);
    }

    /// A press on the settings screen: the beam slider (starts a drag), the
    /// Size button or a toggle square.
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        gadget::settings_press(host, event)
    }

    /// A pointer movement with a button held on the settings screen: a
    /// dragged beam slider follows the pointer.
    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        gadget::settings_drag(host, event)
    }

    /// The button released on the settings screen: a dragged beam slider
    /// sends its final value to the server.
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        gadget::settings_release(host, event)
    }

    /// `/mininggadgets info|energy|range|upgrade`: the harness controls the in-game
    /// check uses (there is no modification table or settings screen in slice 1).
    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new("mininggadgets info"));
        event
            .commands
            .push(Command::op("mininggadgets energy <amount:integer>", 2));
        event
            .commands
            .push(Command::op("mininggadgets range <size:integer>", 2));
        event
            .commands
            .push(Command::op("mininggadgets upgrade <name:word>", 2));
        event
            .commands
            .push(Command::new("mininggadgets filter list"));
        event
            .commands
            .push(Command::op("mininggadgets filter add <item:text>", 2));
        event
            .commands
            .push(Command::op("mininggadgets filter remove <item:text>", 2));
        event
            .commands
            .push(Command::op("mininggadgets filter clear", 2));
        event
            .commands
            .push(Command::op("mininggadgets filter whitelist", 2));
        event
            .commands
            .push(Command::op("mininggadgets table insert <name:word>", 2));
        event
            .commands
            .push(Command::op("mininggadgets table extract <name:word>", 2));
    }

    /// The command bodies, in the acting player's own state. The arguments are
    /// parsed and resolved by the server's dispatcher, so this only reads the held
    /// gadget and answers — with the retired bundle's wording, which the in-game
    /// check matches.
    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let literals: Vec<&str> = event.command.literals.iter().map(String::as_str).collect();
        let player = match event.source {
            CommandSource::Player { player, .. } => Some(*player),
            _ => None,
        };
        let integer = |name: &str| match event.command.argument(name) {
            Some(CommandArgumentValue::Integer(amount)) => Some(*amount),
            _ => None,
        };
        let word = |name: &str| match event.command.argument(name) {
            Some(CommandArgumentValue::String(word)) => Some(word.clone()),
            _ => None,
        };
        let line = match (literals.as_slice(), player) {
            (["mininggadgets", "info"], Some(player)) => gadget::info_line(host, player)
                .unwrap_or_else(|| "Hold a Mining Gadget first.".to_owned()),
            (["mininggadgets", "energy"], Some(player)) => match integer("amount") {
                Some(amount) => match gadget::set_energy(host, player, amount) {
                    Some((energy, capacity)) => {
                        format!("Mining Gadget energy set to {energy}/{capacity} FE.")
                    }
                    None => "Hold a Mining Gadget first.".to_owned(),
                },
                None => "Usage: /mininggadgets energy <amount>".to_owned(),
            },
            (["mininggadgets", "range"], Some(player)) => match integer("size") {
                Some(size) => match gadget::set_range(host, player, size) {
                    Some((range, allowed)) => {
                        format!("Mining Gadget range set to {range} of {allowed}.")
                    }
                    None => "Hold a Mining Gadget first.".to_owned(),
                },
                None => "Usage: /mininggadgets range <size>".to_owned(),
            },
            (["mininggadgets", "upgrade"], Some(player)) => match word("name") {
                Some(name) => {
                    gadget::add_upgrade(host, player, &name).unwrap_or_else(|refusal| refusal)
                }
                None => "Usage: /mininggadgets upgrade <name>".to_owned(),
            },
            (["mininggadgets", "filter", "list"], Some(player)) => {
                gadget::filter_list(host, player)
                    .unwrap_or_else(|| "Hold a Mining Gadget first.".to_owned())
            }
            (["mininggadgets", "filter", "add"], Some(player)) => match word("item") {
                Some(item) => {
                    gadget::filter_add(host, player, &item).unwrap_or_else(|refusal| refusal)
                }
                None => "Usage: /mininggadgets filter add <item>".to_owned(),
            },
            (["mininggadgets", "filter", "remove"], Some(player)) => match word("item") {
                Some(item) => {
                    gadget::filter_remove(host, player, &item).unwrap_or_else(|refusal| refusal)
                }
                None => "Usage: /mininggadgets filter remove <item>".to_owned(),
            },
            (["mininggadgets", "filter", "clear"], Some(player)) => {
                gadget::filter_clear(host, player).unwrap_or_else(|refusal| refusal)
            }
            (["mininggadgets", "filter", "whitelist"], Some(player)) => {
                gadget::filter_toggle_whitelist(host, player).unwrap_or_else(|refusal| refusal)
            }
            (["mininggadgets", "table", "insert"], Some(player)) => match word("name") {
                Some(name) => {
                    gadget::table_insert(host, player, &name).unwrap_or_else(|refusal| refusal)
                }
                None => "Usage: /mininggadgets table insert <name>".to_owned(),
            },
            (["mininggadgets", "table", "extract"], Some(player)) => match word("name") {
                Some(name) => {
                    gadget::table_extract(host, player, &name).unwrap_or_else(|refusal| refusal)
                }
                None => "Usage: /mininggadgets table extract <name>".to_owned(),
            },
            (["mininggadgets", "filter", ..], None) => "Hold a Mining Gadget first.".to_owned(),
            (["mininggadgets", "table", ..], None) => "Hold a Mining Gadget first.".to_owned(),
            (["mininggadgets", _], None) => "Hold a Mining Gadget first.".to_owned(),
            _ => return Flow::Continue,
        };
        let _ = host.commands().feedback(Text::literal(line));
        Flow::Cancel
    }
}

/// The three gadget tiers' Part: the air use and the tooltip. A right click on a
/// *block* is the global hook, because it must be able to claim the click before
/// the block's own use; these two are per item, so the game calls them only for
/// the gadget and the port never has to ask which item it holds.
struct Gadget;

#[mod_api::horizon_part]
impl ItemPart for Gadget {
    /// `Item.use`: a right click in the air ray-casts to the beam range and fires.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        gadget::use_in_air(host, event)
    }

    /// The gadget's tooltip: its charge, its per-block price and its range.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        gadget::tooltip(host, event);
    }

    /// `Item.getUseDuration`: 72000 like upstream's gadget, so a right
    /// click becomes a held use whose ticks the continuation counts.
    fn use_duration(&self, _host: &dyn mod_api::Host, event: &mut mod_api::UseDurationEvent<'_>) {
        event.duration = 72000;
    }

    /// `Item.onUseTick`: the held-use continuation (see
    /// `gadget::on_use_tick`); the press pulse stays in the hooks above.
    fn on_use_tick(&self, host: HostSide<'_>, event: &mut mod_api::OnUseTickEvent<'_>) {
        gadget::on_use_tick(host, event);
    }

    /// The held use ended: clear the pulse guard so the next press is a
    /// fresh pulse again.
    fn release_using(&self, host: HostSide<'_>, event: &mut mod_api::ReleaseUsingEvent<'_>) {
        gadget::release_using(host, event);
    }
}

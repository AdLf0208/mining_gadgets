//! The renderblock ghost: the client draw and block-entity half of the
//! stand-in block the gadget leaves over a cell it is counting down.
//!
//! The server half (placing, restaging and restoring the ghost around the
//! held countdown) lives in [`crate::gadget`]; this file owns the block
//! entity's own hooks: it creates the empty payload the placer merges into,
//! ticks it so an abandoned ghost regrows, sends it to clients, and draws the
//! original block with the crack overlay the countdown's stage names.

use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTicksEvent, BlockEntityTypeKey, BlockEntityUpdateTagEvent, BlockPart, ClientHost,
    Compound, Host, LevelSide, Registrar, ServerHost, Tag,
};

use crate::runtime::{GHOST_UV, ghost_edge_quads, ghost_faces};

/// The ghost block's id (this mod's namespace).
pub(crate) const GHOST_BLOCK: &str = "mininggadgets:renderblock";
/// The block entity type's path.
pub(crate) const GHOST_TYPE: &str = "renderblock";
/// The NBT key of the original block id the ghost draws.
pub(crate) const NBT_BLOCK: &str = "GhostBlock";
/// The NBT key of the original state's canonical text (`/setblock`'s form):
/// the exact properties, which the draw parses back and a reload regrows from.
pub(crate) const NBT_STATE: &str = "GhostState";
/// The NBT key of the crack stage (0..=9).
pub(crate) const NBT_STAGE: &str = "GhostStage";
/// The NBT key of the break style: 1 when the ghost fades instead of shrinking.
pub(crate) const NBT_FADE: &str = "GhostFade";

/// The ghost's block entity type, built in `Hooks::register`.
pub(crate) fn declare(registrar: &mut dyn Registrar) -> BlockEntityTypeKey {
    registrar
        .block_entity_type(GHOST_TYPE)
        .blocks(&[GHOST_TYPE])
        .build()
}

/// The ghost's block entity half.
pub(crate) struct GhostPart;

#[mod_api::horizon_part]
impl BlockPart for GhostPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for GhostPart {
    /// `EntityBlock.newBlockEntity`: an empty shell; the placer merges the
    /// original block id and the crack stage in right after the block.
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    /// The ghost regrows from its tick, so it must tick.
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        crate::gadget::ghost_tick(host, event.pos, &mut event.entity);
    }

    /// What clients get: the whole saved payload (the block id and the
    /// stage the draw reads).
    fn block_entity_update_tag(
        &self,
        event: &mut BlockEntityUpdateTagEvent<'_>,
    ) -> Option<Compound> {
        Some(event.entity.nbt.clone())
    }

    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        draw(host, event);
    }
}

/// Draw the block the ghost stands for in its exact state, shrunk by the
/// countdown's stage, with its crack overlay (a full-face quad per cube face
/// at that stage) and the outline frame.
fn draw(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    let nbt = &event.entity.nbt;
    // The exact state text wins; a ghost saved before it existed draws its
    // id's default state.
    let text = match nbt.get(&(*NBT_STATE).into()) {
        Some(Tag::String(text)) => text.to_string_lossy(),
        _ => match nbt.get(&(*NBT_BLOCK).into()) {
            Some(Tag::String(id)) => id.to_string_lossy(),
            _ => return,
        },
    };
    let Some((id, props)) = crate::runtime::state_text_parts(&text) else {
        return;
    };
    let Some(block) = host.block_key(id) else {
        return;
    };
    let stage = match nbt.get(&(*NBT_STAGE).into()) {
        Some(Tag::Int(stage)) => (*stage).clamp(0, 9) as u8,
        _ => 0,
    };
    let fade = matches!(nbt.get(&(*NBT_FADE).into()), Some(Tag::Byte(1)));
    let style = crate::runtime::break_style(i32::from(fade));
    let draw = &mut *event.draw;
    // The ghost shrinks as its countdown runs (upstream's shrink), about the
    // block's centre so it stays in its cell; stage 0 is full size. Under the
    // fade style it keeps its size and the crack overlay dims instead (the
    // quad colour carries no alpha at this pin, so the fade is a dimming - a
    // recorded semantic difference).
    let scale = crate::runtime::ghost_scale_styled(style, stage);
    let dim = crate::runtime::ghost_overlay_dim(style, stage);
    let shrunk = (scale - 1.0).abs() > 1e-4;
    if shrunk {
        draw.push();
        draw.translate([0.5, 0.5, 0.5]);
        draw.scale([scale, scale, scale]);
        draw.translate([-0.5, -0.5, -0.5]);
    }
    let mut model = draw.block(block, &props);
    if !model && !props.is_empty() {
        // A property the model does not know must not hide the ghost: draw
        // the default state instead.
        model = draw.block(block, &[]);
    }
    // Both sprite spellings the draw context documents are tried, the first
    // that resolves kept: the block atlas's key form has differed between
    // builds (measured: only the bare `block/...` form resolved, run
    // 50170328760).
    let mut crack_sprite = "";
    let mut cracks = 0;
    let crack_colour = dimmed(0xFF_FF_FF, dim);
    for name in [
        format!("block/destroy_stage_{stage}"),
        format!("minecraft:block/destroy_stage_{stage}"),
    ] {
        let mut drawn = 0;
        for face in ghost_faces(0.002) {
            if draw.quad(&name, face, GHOST_UV, crack_colour) {
                drawn += 1;
            }
        }
        if drawn > 0 {
            crack_sprite = if name.starts_with("minecraft:") {
                "minecraft"
            } else {
                "bare"
            };
            cracks = drawn;
            break;
        }
    }
    // The frame is the ghost's visible part: crossed ribbons on every cube
    // edge, so it shows from any side even when the crack sprite is not
    // stitched (a resource pack may drop it).
    let mut frame_sprite = "";
    let mut frame = 0;
    let frame_colour = dimmed(0xFF_FF66, dim);
    for (label, name) in [
        ("bare", "block/white_concrete"),
        ("minecraft", "minecraft:block/white_concrete"),
        ("stone", "minecraft:block/stone"),
    ] {
        let mut drawn = 0;
        for quad in ghost_edge_quads(0.002, 0.025) {
            if draw.quad(name, quad, GHOST_UV, frame_colour) {
                drawn += 1;
            }
        }
        if drawn > 0 {
            frame_sprite = label;
            frame = drawn;
            break;
        }
    }
    if shrunk {
        draw.pop();
    }
    if std::env::var_os("MG_BEAM_TRACE").is_some() {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/opencode/mg-beam-trace.log")
        {
            let _ = writeln!(
                file,
                "[mg-ghost] block={id} props={props:?} stage={stage} style={style:?} scale={scale} dim={dim} model={model} crack_sprite={crack_sprite} crack_quads={cracks} frame_sprite={frame_sprite} frame_quads={frame}",
            );
        }
    }
}

/// A colour's channels scaled by `dim` (1.0 keeps it): the fade style dims
/// the overlay because the quad colour carries no alpha at this pin.
fn dimmed(colour: u32, dim: f32) -> u32 {
    let channel = |shift: u32| (((colour >> shift) & 0xFF) as f32 * dim).round() as u32;
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

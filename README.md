# Mining Gadgets — Horizon port

A native Horizon port of **Mining Gadgets 1.18.8**
(`Direwolf20-MC/MiningGadgets`, **MIT**): the Mining Gadget, a laser that mines
the block you aim at — or, with a size upgrade, the plane of the aimed face —
and pays for each block out of its own FE buffer.

**LOCAL-ONLY** until the maintainer approves publishing (ARCHITECTURE.md §8 of
the porting campaign). MIT is licence rank 0 (permissive); approval is still
required.

This is the **SDK package** layout (mod API 0.2, one flat `.hmod`): the code and
the content travel in one file. Provenance, hashes and the upstream commit are in
`ports/_shared/carry-work/mininggadgets/SOURCE.md` of the porting tree; the
behaviour reading is in `FINDINGS.md`; the ladder, deviations, gaps and the
migration record are in `notes.md`; what is carried and what is written is in
`CONTENT.md`.

## Layout

```
horizon-mod.toml           the only manifest: id, version, api 0.2, [native] pins
Cargo.toml                 one crate; its only dependency is horizon-mod-api from .horizon/sdk/
src/lib.rs                 the one #[mod_api::horizon_mod] impl Hooks, and the gadget item Part
src/gadget.rs              the glue: component data, the FE capability, the laser, the commands
src/ghost.rs               the renderblock block entity: its payload, draw and regrow
src/table.rs               the Modification Table's block, menu and screen rules
src/runtime.rs             pure logic (cost, reserve, plane, dig time, ghost rules) with its unit tests
assets/mininggadgets/…     the jar's item models, textures, names and 26.3 model definitions
data/mininggadgets/…       the item declarations, recipes, creative tab, menus and the c: convention tags
LICENSE, LICENSE-NOTICE.md the MIT text and where it was read from, inside the package
mininggadgets.hmod         the deliverable (built by the hosted pipeline)
tools/{assemble_content.py,e2e.sh,read-*.py}  the content assembler, the in-game scenario and its readers
```

`src/runtime.rs` is the campaign's rule: the pure decisions are a plain module
with no `mod_api` types, so they are tested alone and do not change when the
glue does.

## Building and testing

Everything runs on the campaign's GitHub-hosted pipeline (Tier G); a slice is
built, tested and played on the runner, never with a host-side `cargo`:

```sh
ports/tools/gh-slice.sh prepare  mininggadgets
ports/tools/gh-slice.sh dispatch mininggadgets
ports/tools/gh-slice.sh await    mininggadgets <run-id>
ports/tools/gh-slice.sh mirror   mininggadgets <run-id>
```

The workflow runs fmt/test/clippy, builds the package twice (byte-identical),
runs `cargo horizon-mod check` and `fits`, and plays `tools/e2e.sh` on a
launcher-built game carrying the package, plus the inverted `SELFTEST=1` leg
that must fail. Local build slots are fallback-only (vision or hosted timing
failures), never the default.

## What the port does

Right click a block with the gadget: the aimed face's plane (one block, or a
3×3/5×5/7×7 square with a size upgrade) is mined, each block costing 200 FE
plus every active upgrade's own price, rolled with silk touch and fortune when
those upgrades are active, and the gadget locks for the plane's dig time. Right
click in the air ray-casts first; both routes are clipped to the beam's length,
so a block beyond it is never mined. Holding the button keeps mining after each
block's dig countdown; while it counts down, every plane cell stands as a
`mininggadgets:renderblock` ghost that draws the original block in its exact
state, cracks down over the countdown and shrinks, and the release restores
every cell property-exact. The beam draws while a gadget is held and aimed, and
`/mininggadgets info` reports the charge. The Modification Table (menu, screen,
filter slots, Extract button that takes the selected card or the most recent
one), the settings controls, the magnet, freezing, light placer and void junk
upgrades are in too. Battery upgrades raise the
buffer's capacity (the creative one to `Integer.MAX_VALUE`), and installing the
creative battery fills it. Sneak-use opens the gadget's own settings screen,
whose Size control cycles the mining range, whose Mode control cycles the
plane's shape (Automatic, Normal, 2 Down Pathway - stored on the gadget as its
size-mode component and read by every mining route), whose beam-range slider
drags the beam's length (written to the gadget as its beam-range component and
read by the beam draw and every shot route), whose freeze-delay slider times how
long an untouched ghost waits before it regrows (written to the gadget as its
freeze-delay component and read by the ghost idle sweep), whose Precision button
ends a
held use after the first plane (stored on the gadget as its precision component;
upstream stops the use in the block countdown), whose squares toggle the
toggleable upgrades, and whose Visuals button opens the colours page: six
sliders for the laser's outer and inner RGB colours, the two-colour preview and
the Shrink/Fade ghost break style, stored on the gadget and read by the beam
draw and the ghost draw (the press travels to the server as a payload, which
writes the held gadget).

**Not ported yet:** the laser sound loop (the settings screen's volume slider is
`blocked(no-audio-capture)`: the play surface exists, the capture surface
refuses without a live output device), particles, the first-person animation,
and the ghost's regrow animation.
`notes.md` has the full gap list and the pin gaps behind it.

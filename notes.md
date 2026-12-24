# Mining Gadgets — port notes (slice 1: the gadget's laser and its FE)

Ported from **Mining Gadgets 1.18.8** (`mininggadgets-1.18.8.jar`, SHA-1
`2f97c2d52b384a59d54ec68bd6271608a775ad30` = the ATM10 record) for Minecraft
Java 1.21.1 / NeoForge. **MIT → licence rank 0**; local-only until publishing is
approved (ARCHITECTURE.md §8). Pin **`1d63e0a5`**
(`game.rs` `64813cf4…`), mixins **`5a64af93…`** (schema 6).

Status: **ported-partial** — slice 1 (the gadget item, its right-click laser,
the aimed-face plane, the per-block FE price and the upgrade data model) is
implemented and verified in-game. The held-use trigger, the renderblock ghost,
the client beam/particles/sounds, the settings and filter screens, the
Modification Table and the remaining upgrade effects are the gap list below.

**2026-11-18 — republished as an SDK package (`api = "0.2"`, version 0.2.0).**
Horizon's mod-API merge retired `.hnmod`; this port is now one flat
`mininggadgets.hmod` built against SDK nightly `0b14f8a` / mixins `e59da90`.
`src/runtime.rs` is byte-identical to the retired bundle's and its 24 tests are
unchanged; only the glue, the manifest and the packaging were rewritten. The
sections below are the 0.1.0 record (kept as the behaviour's evidence);
[`## Migration to the SDK format`](#migration-to-the-sdk-format-020-2026-11-18)
is the current layout, the wire table, the traps and the gap list. The e2e logs
in `ports/_shared/evidence/mininggadgets/` are **historical**: no 0.2.0 in-game
run exists (no `horizon-launcher` on this machine).

**Why this mod now:** it is the rank-0 `content`/`deep` core mod the queue
offered next (`precheck-mod.py mininggadgets` → `DISPATCHABLE`, jar licence MIT,
rank 0, no unported dependency). `ports/_shared/queue/brief-mininggadgets.md`
is the brief.

## Class + tier and the approach

- **Class:** `content`; **tier:** `deep` (source-map row, ledger).
- **Approach:** per `horizon/docs/modpacks.md` a deep content mod is an **agent
  port** — carried content (items, models, textures, lang, recipes) plus native
  Rust. This slice builds an item and its world effect; it adds no entity,
  renderer or dimension.

## What the slice does

- **The item.** `mininggadgets:mininggadget` (MK3), `_fancy` (MK2) and `_simple`
  (MK1), all one item class upstream and all three declared from
  `minecraft:stick` with `max_stack_size: 1` and `minecraft:max_damage:
  1_000_000`. The damage is the **charge bar**: upstream's `getMaxDamage`
  returns `MAXPOWER` and its bar reads the FE buffer, so the native half mirrors
  the charge into `damage` (`MAX_ENERGY - energy`).
- **The trigger.** Right click. `use_item_on` fires at the aimed block's face;
  `use_item` ray-casts to the beam range when the click meets no block. A held
  gadget **claims the click**, as upstream cancels `RightClickBlock`, so it
  never places the off-hand torch.
- **The plane.** `MiningCollect.collect` is reproduced exactly: `range == 1` is
  the aimed block; wider ranges are the square on the hit face's plane, oriented
  by the face (the player's facing stands in for "up" on a top/bottom face), with
  `NORMAL` centred, `PATHWAY` digging `range-2` up and 1 down, and `AUTO` doing
  that within 2 blocks of the player's feet. Targets are filtered by upstream's
  `isValid`: no air, no fluid that is not waterlogged, no hardness below 0, no
  block entity, no door.
- **The price.** `getEnergyCost = 200` base plus every *active* upgrade's
  `costPerBlock` (silk 100, void 10, magnet 25, fortune 1/2/3 = 30/60/100,
  efficiency 1..5 = 10/20/30/40/50); a `battery_creative` makes it 0. A shot
  needs `cost * range * range` in the buffer before it starts (`canMine`), then
  pays `cost` **per block actually broken**.
- **The break.** 0.2.1 uses the **player-authorized** break
  (`PlayerRef::destroy_block`, `ServerPlayerGameMode.destroyBlock`), so every target passes the
  player's own checks (spawn protection, game-master permission) before it is removed — see
  `## Review fixes (2026-11-18)`. 0.2.0 used `native_machine_destroy_block(pos, Some(&tool), false)`
  (the actor-free `Level.destroyBlock`) with a throwaway `tempTool` carrying the upgrades'
  enchantments; that path took no protection check, and the authorized path takes no tool, so the
  silk/fortune **drop** effect is gone (gap 7) while both upgrades still cost their FE. Drops pop as
  item entities (no Magnet yet), rolled for the held gadget — which is why the items now declare
  `minecraft:tool` (gap 8).
- **The dig time.** Upstream's `getHardness` — the plane's average
  `hardness * 30 / toolSpeed` (8, plus `efficiency²+1`, times Haste, over 3 under
  Mining Fatigue) scaled by the range — is the block's countdown. Slice 1 has no
  ghost block to count down, so it becomes the **item cooldown** of the shot
  instead: a harder plane locks the gadget for longer. That is a recorded
  deviation, not a silent substitution.
- **The energy store.** The gadget declares `Capabilities.Energy.ITEM` through
  `item_energy_buffer` (API 307): 1,000,000 FE, unlimited insert/extract per
  call, exactly upstream's `EnergyStorageItemstack` capacities. The engine keeps
  the amount in the stack's `minecraft:custom_data` as `horizon_energy`, so a
  charger or a battery from another port can fill the gadget.
- **The upgrade data model.** `mininggadgets:upgrades`, a list of
  `{name, active}`, read and written by base name (`fortune_2` is a
  `fortune_1`, `battery_creative` a `battery` of tier 4) exactly as
  `UpgradeTools` matches. The 24 cards are carried as content items whose ids
  are the jar's (`upgrade_silk` → the `silk` upgrade); upstream's card carries
  no data either.
- **The tooltip** shows the charge (`mininggadgets.gadget.energy`), the
  per-block price and the range, from the jar's own lang keys.

## Hooks (all stamped; no pending hook is named)

| Hook (API) | Helper | What it does |
|---|---|---|
| `component_types` (65) | `component_types.rs` | registers `mininggadgets:upgrades` and `mininggadgets:range` before content loads |
| `item_energy_buffer` (307) | `item_energy_buffer.rs` | the gadget's 1,000,000 FE `Capabilities.Energy.ITEM` buffer |
| `use_item_on` (13) | `use_item_on.rs` | right click on a block: fire at that face, claim the click |
| `use_item` (13) | `use_item.rs` | right click in the air: ray-cast to the beam range, fire |
| `tooltip` (12) | `tooltip.rs` | charge, per-block price, range |
| `register_commands` (8) | `register.rs` | `/mininggadgets info\|energy\|range\|upgrade` |
| `perform_command` (8) | `perform.rs` | the command bodies, in the acting player's state |

7 injections, 2 modules, 0 unstamped.

## The pin facts that shaped this slice

1. **No item-energy helpers were needed to invent anything.** ARCHITECTURE §3's
   gap row ("no energy/FE helper surface") is about moving FE *between block
   entities*; at this pin `item_energy_buffer` (API 307) **is** stamped and the
   engine has `native_item_energy`, `native_item_energy_insert` and
   `native_item_energy_extract` (`game/native_item_energy.rs`), keeping the
   amount in the stack's `custom_data`. So the gadget carries a real FE buffer
   instead of a stand-in.
2. **There is no hook before a block's own use.** `native_use_item_on` "hears a
   right click with an item on a block **once the block let it through**", so a
   chest still opens its screen before the gadget is asked (upstream cancels
   `RightClickBlock` earlier). The gadget still refuses the block entity and
   spends nothing — the e2e's phase B records the screen opening and closes it.
   Gap: "a pre-block-use interaction hook a mod can claim".
3. **`break_speed` is pending**, so per-stack tool stats cannot be read — not
   needed here: the gadget breaks through `native_machine_destroy_block` and
   mines nothing by hand.
4. **A content item naming a native component type requires the native half.**
   The first build gave each upgrade card a `mininggadgets:upgrade` component;
   the **content-only** launch refused the whole mod (`mininggadgets:upgrade is
   not a known component type`) and the `.hmod` was unusable on its own. The
   cards dropped it (upstream has no such data) and the `.hmod` now loads on an
   unmodded game — see `hmod-load.log`.

## Content (`.hmod`)

`content/` is generated by [`tools/assemble_content.py`](tools/assemble_content.py)
from the jar; [`content/README.md`](content/README.md) lists every carried and
every written file. 155 entries: 27 item model definitions, the jar's item
models and textures (the three Blockbench gadget models included), `en_us.json`,
26 recipes upgraded to 26.3, 27 item declarations and the nine `c:`
convention tags the recipes use.

## Verification

Pin **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`**, mixins
**`5a64af938ec86b00d53d16a408aabc0038fb3e57`** (schema 6); checkouts
`ports/_shared/pins/horizon-1d63e0a` and `.../horizon-mixins-5a64af9`. Every
build/test/e2e ran through `ports/tools/build-slot.sh` with
`CARGO_INCREMENTAL=0`; no bare cargo, no `--target-dir`. Evidence:
`ports/_shared/evidence/mininggadgets/`.

| Step | Evidence | Result |
|---|---|---|
| runtime TDD (red) | `test-red.log` | **0 passed, 22 failed** — every body `todo!()` |
| runtime TDD (red, second cycle) | transcript | `face_of`/`known_upgrade` watched failing: **22 passed, 2 failed**, then green |
| runtime tests (green) | `test-green.log` | **24 passed**, 0 failed |
| fmt | `fmt.log` | `cargo fmt --all -- --check` exit 0 |
| clippy | `clippy.log` | `--all-targets -- -D warnings`, exit 0 |
| stage + check | `horizon-check.log` | `cargo_exit: 0`, **0 warnings** |
| embedded test | `horizon-test.log` | `test result: ok. **24 passed**; 0 failed; 1240 filtered out` |
| fast build | `horizon-build.log` | `cargo_exit: 0`, 0 warnings |
| e2e | `e2e.log` | **PASS**, `EXIT:0` |
| fail-capability | `e2e-selftest.log` | `SELFTEST=1` → **EXIT:1** (`the buffer is 9800 FE, expected 9700`) |
| log checker | `check-e2e-logs.py mininggadgets --strict` | `logs=2 ok=2 missing-exit=0 bad-exit=0` |
| `.hmod` build/check | `package-hmod.log` | 100,098 B, `62fbb4a6…2e9a`, 155 entries, “no code: content only” |
| `.hnmod` | `package-hnmod.log` | 16,372 B, `a4d503d4…38ea`, 11 entries |
| load-check | `hmod-load.log` | **PASS** with `--dev-mod <the .hmod>` on the shared unmodded game; the same ids are unknown without it |

### In-game transcript (quoted from `e2e.log`)

```
  Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1, upgrades empty, t=168
== A: one stone block, aimed west face -> air, one drop, 200 FE ==
  block 202,101,0 -> minecraft:air; cobblestone 1
  buffer: 9800 FE
== B: a chest (block entity) is not a target ==
  use-item: {"block":null,...,"ok":true,"screen":"container"}
  the chest's own use ran first: screen=container
  buffer: 9800 FE
  block 202,101,2 still minecraft:chest, buffer untouched
== C: bedrock (hardness -1) is not a target ==
  buffer: 9800 FE
  block 202,101,-2 still minecraft:bedrock, buffer untouched
== D: size_1 + range 3 mines the whole aimed face ==
  buffer: 8200 FE
== E: 300 FE is below the plane's 1,800 FE reserve ==
  buffer: 300 FE
  block 202,101,0 still minecraft:stone, buffer untouched
== F: a flat buffer does nothing ==
  buffer: 0 FE
  block 202,101,0 still minecraft:dirt
PASS: the laser broke the aimed stone block and dropped its cobblestone for 200 FE, left a chest and bedrock alone, mined a 3 x 3 face for 1,800 FE, refused an underfunded plane and an empty buffer, and every control left the buffer untouched
EXIT:0
```

The run is fail-capable three ways: `SELFTEST=1` flips A's energy assertion and
the run exits 1; phases B, C, E and F are controls that must *not* change the
world (a chest, bedrock, an underfunded plane, an empty buffer); and the
content-only leg (`hmod-load.sh`) shows the same ids unknown without the package.

### Packaged artifacts

| File | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `content/mininggadgets.hmod` | 100,098 B | `62fbb4a64dc47f62f70ab56c0c08dbd7506959fe36af9fb727bd152cd7a02e9a` | 155 |
| `mininggadgets-0.1.0.hnmod` | 91,376 B | `b49bb4b25b2268acfc504e9db42aaf8b3134ea8c304968fef3349c74095cac0c` | 13 |

### Campaign gates at this touch

- `python3 ports/tools/precheck-mod.py mininggadgets` → exit 0, `DISPATCHABLE`,
  jar licence MIT (rank 0).
- `python3 ports/tools/check-skills.py --notes ports/mininggadgets` → the
  `Skills:` line below.
- `tools/test_template.py` / `tools/test_stage.py` are the inherited scaffold
  fixtures, written for a one-injection, one-module example bundle and the old
  `ports/horizon` layout; they do not validate this seven-injection bundle (the
  same limitation `quarryplus` and `powah` recorded). They are kept unmodified
  so the scaffold stays comparable with `ports/_template`; the real ladder above
  is the evidence.

## Review repairs (PR #569, 2026-11-11)

Review: `ports/_shared/horizon-mods/reviews/pr-569-mininggadgets.md` (CHANGES_REQUESTED, 3 items + findings).

| Reviewer's item | This job |
|---|---|
| artifact not staged; PR/release prose names the older hash | **orchestrator** (no write access; the entry and file are the new digest) |
| **P1: `fire` uses the playerless `native_machine_destroy_block`, which ignores the acting player's break rules** | **fixed**: every target is checked with `Game::block_action_restricted` (spectator breaks nothing; an adventure player only what `minecraft:can_break` allows) before it is charged or broken |
| **P2: `use_item_on` runs after the block interaction, so clicking a lever toggles it** | **fixed**: the block-click half now uses the `right_click_block` hook (API 21), which runs before `ServerPlayerGameMode.useItemOn` and cancels the click; `use_item_on.rs` is gone, `right_click_block.rs` replaces it at the same place in the plan |
| **P2: `amplifier("haste").unwrap_or(0)` conflates no Haste with Haste I** | **fixed**: the level is `amplifier + 1` when present and 0 only when absent, and `break_ticks` now treats `haste` as the level rather than the amplifier |

Tests: `efficiency_and_haste_shorten_the_break_and_fatigue_lengthens_it` now pins Haste I
(tool speed × 1.2) and Haste II (× 1.4) separately — the old code gave Haste I no effect at
all.

Verified: `python3 tools/horizon.py check` in a build slot — the six-injection plan with the
new `right_click_block` hook compiles against the pin, `cargo_exit: 0`
(`ports/_shared/evidence/mininggadgets/review-repairs-check.log`). The embedded test step
was still queued when the report was written.

Artifact: `mininggadgets-0.1.0.hnmod` **93,646 B** `a68c96252a0bf9cf7b81af633652141fed97faea158d5f5a8956ed484cd53d43`.

## Skills

## Embedded content — one `.hnmod` deliverable (2026-11-10)

The content half now travels **inside** the native bundle (the AE2 pattern, proved
on `charginggadgets`): the built `content/mininggadgets.hmod` is carried at
`mixins/mininggadgets/data/mininggadgets-content.hmod`; `embedded_content.rs` writes it to
`.horizon-cache/` at start and appends it to the dev list from one `content_root`
HEAD injection (`cancellable = true`; bindings `root`, `enabled`, `dev`). One
installed `.hnmod` installs both halves, so the split content+code blocker is
gone. `tools/package.py` packs `data/` and refuses a copy that differs from
`content/mininggadgets.hmod`.

Verification (2026-11-10, pin `1d63e0a`, Minecraft 26.3):
- **ladder**: `cargo fmt --check`, `clippy --all-targets -- -D warnings` (0
  warnings), `cargo test` **24 passed / 0 failed**, `horizon.py stage / check / test /
  build` all `cargo_exit: 0` (embedded tests included).
- **artifacts**: `content/mininggadgets.hmod` **100,098 B**, SHA-256 `62fbb4a64dc47f62f70ab56c0c08dbd7506959fe36af9fb727bd152cd7a02e9a`,
  **155** entries; `mininggadgets-0.1.0.hnmod` **91,376 B**, SHA-256 `b49bb4b25b2268acfc504e9db42aaf8b3134ea8c304968fef3349c74095cac0c`, **13**
  entries (rebuilt locally from these sources with `tools/package.py`; a second
  run is byte-identical and `horizon-mod check --kind native-mod` passes);
  `mixins/mininggadgets/data/mininggadgets-content.hmod` is byte-identical to the built `.hmod`.
- **e2e with no `--dev-mod`** (`EMBEDDED=1`): `PASS` + `EXIT:0`; the run printed
  `embedded content: 100098 B, identical to content/mininggadgets.hmod`.
- **control** (`e2e-control.log`, `.horizon-cache` made unusable): the sample id
  is unknown, `PASS` + `EXIT:0` - the content really comes from the bundle.
- **fail leg** (`SELFTEST=1`): `FAIL` + `EXIT:1`.
- `check-e2e-logs.py mininggadgets --strict` green (all logs end `EXIT:<n>`);
  `upstream_ready.py mininggadgets` -> `READY`, exit 0.

The compile ladder ran on the second build machine; the in-game legs ran locally.

Skills: superpowers/using-superpowers, brainstorming, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

`cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` were run
before hand-back; `#[allow(..., reason = "…")]` is used only where the injected
module would otherwise report `private_interfaces` (the bundle's own `Game`
parameters) and the `SizeMode` variants slice 1 never constructs.

## Deviations and gaps (slice 1)

1. **Pulse-first held use (0.2.14).** Upstream starts a 72,000-tick use and
   mines each block only after its dig countdown behind a ghost. This port
   fires the first block instantly on the press (the slice-1 pulse, dig
   time as item cooldown), then continues tick by tick while held: each
   following block breaks only after its `break_ticks` countdown, and
   releasing mid-countdown pays nothing further. The first-block instant
   break (no ghost countdown) remains the deviation; see the helduse
   section below.
2. **No renderblock ghost.** Upstream replaces each target with a ghost block
   that draws the original, cracks down over `hardness*30/toolSpeed` ticks and
   regrows if you look away. That needs a block entity with a client renderer
   (`render_shape` + API 19/20) and a per-block countdown; slice 1 breaks the
   block when the shot lands. **Superseded in 0.2.15 for the aimed cell** -
   see the renderblock ghost section (the whole-plane ghost, exact state
   properties and the regrow animation remain open).
3. **Client half partial**: the beam landed in 0.2.13 (aimed gadget
   draws its laser — see the clienthalf section). Still absent: laser
   sound loop, particles, first-person model animation, and the
   standalone settings screen (`MiningSettingScreen` — no item-scoped
   screen part exists at this pin). The filter screen landed in 0.2.11
   and the settings controls (Size cycle button + toggleable-upgrade
   squares) in 0.2.12, both on the modification table screen (see the
   filterscreens and settings sections); the size-mode, visuals,
   precision, volume and freeze-delay controls have no port components
   and remain unported.
4. **Modification Table menu landed in 0.2.9, its Extract button in
   0.2.10** (see the modtablemenu and mgextract sections below): the
   screen button removes the most recently installed upgrade (upstream
   clicks a named card icon in its scrolling panel — per-card selection
   is the remaining deviation), and the take-out +
   `/mininggadgets table extract` command route stays equivalent. The
   `/mininggadgets upgrade <name>` command remains a **harness control**
   writing the same `mininggadgets:upgrades` list (precedent:
   `/powah set`, `/quarryplus area`); `/mininggadgets energy` and `range`
   are the same kind of control. The ghost filter inventory (item 3)
   remains unported behind its harness commands.
5. **Upgrade effects not implemented**: Magnet (drops go to the inventory),
   Freezing, Light Placer, Void Junk. Silk Touch and Fortune **are** honoured
   (the drops are rolled with an enchanted gadget stack). Efficiency only
   shortens the cooldown, as upstream's does via the dig time. **Magnet
   superseded in 0.2.4** — see the magnet section below (drops route to the
   firing player's inventory); **void junk landed in 0.2.5** once the filter
   surface below unblocked it (void is the outer gate over magnet routing);
   **freezing landed in 0.2.6** (see the freezing section below); **light
   placer landed in 0.2.7** (see the light placer section below). Item 5 is
   now fully landed.
6. **No energy interop beyond the buffer**: the gadget answers
   `Capabilities.Energy.ITEM` and keeps its charge in `custom_data`, so a
   charging block from another port can fill it, but this slice ships no charger
   and does not pull FE at all.
7. **The battery upgrades do not enlarge the buffer.** Upstream stores capacity
   in a second component (`forge_energy_max_energy`) and the bar follows it;
   slice 1 fixes the buffer at 1,000,000 (the base value) and records battery
   tiers in the upgrade list without effect. **Superseded in 0.2.3** — see the
   battery section below: capacity now derives from the installed tier; the
   creative fill-on-install landed in **0.2.17** (see the creative battery
   section at the end).
8. **A container target still opens its screen** (pin gap 2 above); the gadget
   refuses to break block entities, so nothing is lost but the click.
9. **The blocks and the advancement/loot data** (`modificationtable`,
   `minerslight`, `renderblock`, recipe advancements) are not carried.
   **Minerslight superseded in 0.2.7**: the block is now declared from
   vanilla's light template at level 14 (see the light placer section);
   `modificationtable` and `renderblock` remain not carried.

## Provenance (upstream analysis)

Repository `https://github.com/Direwolf20-MC/MiningGadgets`, tag **`v1.18.8`**
(commit `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, `minecraft_version=1.21.1`);
clone deleted after the findings were written. Files read and behaviours
extracted: [`FINDINGS.md`](FINDINGS.md). The jar stays as licence evidence in
`ports/_shared/licence-cache/mininggadgets-1.18.8.jar` (provenance:
`ports/_shared/carry-work/mininggadgets/SOURCE.md`). Clean-room rewrite: no Java
was copied or translated and no jar was decompiled.

### Mode B + AE2 embedding (2026-11-10) — one listable artifact, re-verified

Pin unchanged (`1d63e0a5…` / `5a64af93…`, schema 6, `game.rs`
`64813cf4…f80f`). The session rebuilt the port from its current sources and
applied the **AE2 embedding pattern** so one `.hnmod` installs the content and
the code (the registry keeps one file per project): `mixins/mininggadgets/data/mininggadgets-content.hmod`
is the built `content/mininggadgets.hmod` byte for byte, `mixins/mininggadgets/embedded_content.rs`
compiles it in with `native_data!`, and the `embedded-content` `[[injection]]`
(`target = "horizon_client::game::mods::content_root"`, `kind = "HEAD"`,
`cancellable = true`, bindings `root`/`enabled`/`dev`) writes it to the game's
`.horizon-cache` and appends it to the dev-mod list. `tools/package.py` refuses
an embedded copy that differs from the built hmod.

All compile/e2e steps ran through `ports/tools/build-slot.sh` with
`CARGO_INCREMENTAL=0`; the ladder is the shared `tools/ladder-embed.sh`
(hmod build → embed → hnmod → fmt → clippy → test → stage/check/test/build),
evidence `ports/_shared/evidence/mininggadgets/ladder-*`.

| Step | Result |
|---|---|
| `cargo fmt --all --check` / clippy `-D warnings` | exit 0, **0 warnings** |
| `cargo test --locked --offline` | **24 passed**, 0 failed |
| `horizon.py stage/check/test/build` | `cargo_exit: 0` in every step |
| `content/mininggadgets.hmod` | **100,098 B**, `62fbb4a6…2e9a`, **155 entries**, "no code: content only" |
| `mininggadgets.hnmod` (single artifact, carries the content) | **91,376 B**, `b49bb4b2…cac0`, **13 entries** |
| e2e (with `EMBEDDED=1`, the shipped shape) | default **PASS + `EXIT:0`** / selftest **FAIL + `EXIT:1`** |
| `check-e2e-logs.py mininggadgets --strict` | green (`logs=… ok=…`, exit 0) |
| `upstream_ready.py --copyleft mininggadgets` | **READY**, exit 0 |

Fail-capability: the selftest/negative legs flip a real assertion and exit
non-zero; the embedded shape is the one the artifact ships (no `--dev-mod`), and
the e2e checks the bundle wrote its content out (or the loader reports
`content from 1 mod(s)` when the game consumes the file).

## Migration to the SDK format (0.2.0, 2026-11-18)

Horizon's mod-API merge (#16941, launcher ≥ 0.2.70; PR #17992 cleans up the old files)
retired `.hnmod`, and the registry closed this port's former submission **#833**
(`mininggadgets` 0.1.0) with that purge. **0.2.0** is the same behaviour republished as one
flat SDK `.hmod`: `horizon-mod.toml` with `api = "0.2"`, one `impl mod_api::Hooks`, the
content at the package root. `src/runtime.rs` and its tests carry over **byte-identical**;
only glue, manifest and packaging were rewritten.

Pins: SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (2026-11-18,
`package_format` 6, `content_api` "0.2"), mixins
**`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`**, game 26.3. The SDK is cached in-tree at
`ports/_shared/sdk/0b14f8a/` and lives in the port at `.horizon/sdk/` (gitignored) for
offline builds. `horizon-launcher` is **not installed** here, so there is no 0.2.0 in-game
run (see the gaps).

### The retired tree, and where it is

Everything the brief listed was **moved** (never copied) to
`ports/_shared/evidence/mininggadgets/retired-hnmod-0.1.0/` **before the first build**:
`mixins/` (the plan, `runtime.rs`, `support.rs`, the 7 hook helpers, the embedded content
and its helper), `compatibility.json`, `rust-toolchain.toml`, `content/` (after the carry
below), `tools/{audit,horizon.py,package.py,package.sh,test_stage.py,test_template.py}`,
`mininggadgets.hnmod`, `mininggadgets-0.1.0.hnmod`, and the port's own `AGENTS.md` (it told
the reader to open `compatibility.json` and run `tools/horizon.py`). `Cargo.lock` was
deleted, not kept — it is packed and changes the artifact.

Two more tools went the same way once their job was gone: `tools/hmod-load.sh` (loaded the
*content* `.hmod` on the shared unmodded game with `--dev-mod` — a native `.hmod` cannot
load on an unmodded game now, and `tools/e2e.sh`'s `CONTROL_GAME=` leg carries what was
left of it), `tools/ladder-embed.sh` (the old `stage → check → test → build` ladder) and
`tools/notice.py` (injected the notices into a content archive; the SDK build packs the root
`LICENSE`/`LICENSE-NOTICE.md` itself).

### File map (0.1.0 → 0.2.0)

| Old `.hnmod` layout | New SDK package |
|---|---|
| `horizon-mixin.toml` (`[mod]`, `[compatibility]`, 1 `[[module]]` pair, 8 `[[injection]]`) | `horizon-mod.toml` (id/name/version/api/side/capabilities + `[native]` game/horizon/mixins) |
| `Cargo.toml` (`[lib] path = "mixins/mininggadgets/runtime.rs"`, `[workspace] members = ["tools/audit"]`) | `Cargo.toml` (`[lib] path` default `src/lib.rs`, one dependency: `horizon-mod-api` from `.horizon/sdk/`) |
| `mixins/mininggadgets/runtime.rs` | `src/runtime.rs` — **byte-identical** (`ffdd0f07…726f`), `pub mod runtime;` at the crate root, 24 tests |
| `mixins/mininggadgets/support.rs` (`mininggadgets_state`, 503 lines) | `src/gadget.rs` (the same glue, rewritten against hosts/events) + `src/lib.rs` (the one `impl Hooks`) |
| 7 per-hook helper `.rs` files (`component_types`, `item_energy_buffer`, `right_click_block`, `use_item`, `tooltip`, `register`, `perform`) + `embedded_content.rs` | methods of `impl Hooks`, of the item Part, a `Registrar` declaration, or nothing (see the wire table) |
| `content/` (`assets/`, `data/`, its own `horizon-mod.toml`, the built `.hmod`, `README.md`) | package root: `assets/`, `data/`; `content/README.md` → `CONTENT.md` |
| `mixins/mininggadgets/data/mininggadgets-content.hmod` + `embedded_content.rs` (the AE2 write-out) | **gone**: code and content are one package, so there is nothing to embed |
| `compatibility.json`, `rust-toolchain.toml` | **gone**: `[native]` is the pin, and the launcher's toolchain builds |
| `tools/horizon.py`, `package.py`, `package.sh`, `audit/`, `test_stage.py`, `test_template.py`, `hmod-load.sh`, `ladder-embed.sh`, `notice.py` | **gone** (moved to evidence); the SDK ladder is `cargo test` + `cargo horizon-mod build/check/fits` |
| `mininggadgets-0.1.0.hnmod` (93,646 B, 13 entries) | `mininggadgets.hmod` (134,354 B, 163 entries) |

**Kept and updated:** `tools/assemble_content.py` (now writes `assets/` + `data/` at the
package root; re-run, it reproduced all 154 carried files byte for byte), `tools/e2e.sh`
(launcher-built game, `CONTROL_GAME=`), `FINDINGS.md`, `CONTENT.md`, `README.md`
(rewritten for the flat package), `LICENSE` (unchanged) and a new `LICENSE-NOTICE.md`
naming where the licence and the carried art were read from.

### Manifest

- `id = "mininggadgets"` (also the resource namespace), `name = "Mining Gadgets"`,
  `version = "0.2.0"` (the **port's** version, not upstream's 1.18.8),
  `authors = ["Direwolf20", "ErrorMikey", "AdLf0208"]`.
- `api = "0.2"` (exact), `side = "both"` (an integrated server belongs to the client
  installation, so a LAN host and single player need it), `capabilities = ["registries"]`
  (the schema's one value; this package really declares three items).
- `[native] game = "26.3"`, `horizon = "0b14f8a…"`, `mixins = "e59da90…"` replace
  `[compatibility] horizon_revision` and the bundle's mixins revision.
- `[mod] priority = 100` and per-injection kinds are gone; nothing in this slice needed
  ordering (`#[listener(priority = …)]` is the new lever).

### The wire: every 0.1.0 injection, one home each

| 0.1.0 `[[injection]]` / `[[module]]` (hook, API) | 0.2.0 | Mapping notes |
|---|---|---|
| `embedded-content` (`content_root` HEAD, cancellable, the AE2 pattern) | **none** | one flat `.hmod` carries `assets/` + `data/`; the helper existed only to work around the split |
| `component-types` (`component_types` 65) | `Hooks::component_types` | same `Vec<String>`; the two ids are kept for fidelity, though since 2026-11-10 the content no longer names them (the cards carry no component) |
| `item-energy-buffer` (`item_energy_buffer` 307) | `Registrar::item_capability(&ITEM_ENERGY, id, …)` for the three gadget ids, answered by `GadgetEnergy: EnergyHandler` | the retired hook answered a shared output for every item asked; a declaration is keyed by item. The charge stays the **same key** 0.1.0 wrote (`minecraft:custom_data.horizon_energy`), so a gadget charged before the migration keeps its FE — and it is a real `Capabilities.Energy.ITEM` buffer, so another port's charger fills it |
| `right-click-block` (`right_click_block` 21) | `Hooks::right_click_block` → `Flow::Cancel` + `cancellation_result = Success` | `Flow::Cancel` with `Pass` would let the item's own use run next (a double shot); `Success` ends the click as used, which is what upstream's cancel means |
| `use-item` (`use_item` 13) | `ItemPart::use_item` on `Gadget` (attached to the three gadget keys) | the Part is asked only for these items, so the id check the helper needed is gone. `Some(Success)` is the old `claimed = true` |
| `gadget-tooltip` (`tooltip` 12) | `ItemPart::tooltip` on `Gadget` | colours are `0xAARRGGBB` (as `rgba` packs them): `0xFF55FF55` / `0xFFFF5555` / `0xFFAAAAAA` |
| `register-commands` (8) | `Hooks::register_commands` (`RegisterCommandsEvent.commands`) | the same four usages, same permission levels |
| `perform-command` (8, split `&str` words) | `Hooks::run_mod_command` (`CommandInvocation`) | typed: `<amount:integer>` → `CommandArgumentValue::Integer`, `<name:word>` → `String`. The **readout text is byte-identical** to 0.1.0 (`Sight::line` is pinned by a test) |
| `[[module]] runtime` (`crate::game::mininggadgets`) | `pub mod runtime;` | ordinary Rust module, byte-identical |
| `[[module]] state` (`crate::game::mininggadgets_state`) | `src/gadget.rs` | no module plan section any more |

Host API substitutions (every one measured against the SDK source, not guessed):

| 0.1.0 | 0.2.0 |
|---|---|
| `game.held()`, `held_slot()`, `stack_in_mut()`, `hand_stack_replaced()` | `ItemPlace::PlayerHand { player, hand }`: `stack(host)` to read, `edit(host, tx, …)` inside `host.transaction(…)` to write (the place is written and journalled; the inventory sync is the game's) |
| `game.native_item_energy` / `…_insert` / `…_extract` | the declared `ITEM_ENERGY` capability on that place (`amount`/`insert`/`extract`), one implementation for both the trigger and `/mininggadgets energy` |
| `game.block_action_restricted(pos)` | `player.game_mode(host)`: a **spectator** and an **adventure** player break nothing (see the gaps: the `can_break` predicate is unreadable) |
| `game.native_machine_destroy_block(pos, Some(&tool), false)` | `level.destroy_block(host, pos, true, Some(&tool), false)` — same loot path with the enchanted tool, same item-entity drops |
| `game.native_view_hit()` | `player.entity().pick(host, MIN_BEAM_RANGE)` → `ClipHit { block, face }`; `miss` is `false` for a hit, and `BlockFace` is turned into the `[i32; 3]` the plane rules take |
| `game.world.block(pos)` + `game.res.facts()` | `level.block_state(host, pos)`, `level.block(host, pos).id(host)`, `level.fluid_state(host, pos).is_empty()`, `level.block_property(host, pos, "waterlogged")`, `host.block_states().destroy_speed(state)` (the -1 "unbreakable" the rule tests), `host.block_states().has_block_entity(state)`, and the id suffix `_door` for upstream's `DoorBlock` class test |
| `game.yaw`, `game.player.position.y` | `entity.head_yaw(host)` (`getYRot` for a player; `body_yaw` is None for one) and `entity.position(host)[1]` |
| `game.potions.effects.amplifier(…)` | `host.living(entity)` → `living.effects(host)` matched by `EffectKey::id`; the level is `amplifier + 1`, as the 2026-11-11 repair fixed it |
| `game.add_cooldown(item, ticks)` | `player.set_item_cooldown(host, &host.item_cooldown_group(&stack), ticks)` — the group the game files the cooldown under, not a hand-made id |
| `game.native_feedback(Text)` | `host.commands().feedback(Text)` |
| `game.world.game_time` | `level.game_time(host)` |
| `stack.data()` / `data_mut().set_other(k, v)` | `minecraft:custom_data` read whole from `stack.components().as_nbt()` and written back with `apply_components` (so the three keys in one compound survive each other, and the syntax `!minecraft:custom_data` removes it) |

### Build and verify (measured 2026-11-18)

Every compile ran in a `ports/tools/build-slot.sh` lease with `BUILD_LOCAL=1` (the job id
was `mininggadgets-sdk`, steps `test`/`fmt`/`build`/`check`), `CARGO_INCREMENTAL=0`, no
`--target-dir`. `BUILD_LOCAL=1` because the forwarding runner syncs the *port* and then
cannot see this command's relative `cd ports/mininggadgets` (the first attempt failed with
`cd: ports/mininggadgets: No such file or directory` on the far box).

| Step | Result | Evidence |
|---|---|---|
| runtime carried, glue absent | `cargo test` — **24 passed**, on the new crate before any glue existed | `sdk-test-runtime.log` |
| glue, watched red | **24 passed, 10 failed**, every body `not yet implemented` | `sdk-test-red.log` |
| tests | **35 passed**, 0 failed (24 `runtime::`, 11 `gadget::`) | `sdk-test.log` |
| lints | `cargo clippy --all-targets -- -D warnings` exit 0, **0 warnings** | `sdk-clippy.log` |
| format | `cargo fmt --check` exit 0, empty diff | `sdk-fmt.log` |
| package | `rm -f Cargo.lock && cargo horizon-mod build` → `Built ./target/horizon-mod/mininggadgets.hmod` | `sdk-build.log` |
| package, second run | **134,354 B**, sha256 `a1ce0b81…984d` both times (reproducible) | `sdk-build-second.log` |
| registry check | `mininggadgets 0.2.0 (native-mod, format native-1/0b14f8a…/e59da90…, for 26.3)` / `134354 bytes, SHA-256 25e81177…08ea, unsigned`, **EXIT 0** | `sdk-check.log`, `sdk-check-json.log` |
| fits the pinned build | `Mining Gadgets:` / `0b14f8a  made for`, **EXIT 0** | `sdk-fits.log` |
| what it uses | 341 surface entries: 23 hook entries over 8 hook names, 28 methods, 3 capabilities (`registries`, `horizon:energy`, `horizon:item_energy`), 5 part kinds, 2 macros, 97 handles, 20 traits, 163 types | `sdk-uses-from-package.json` |
| `runtime.rs` untouched | `unzip -p mininggadgets.hmod src/runtime.rs \| sha256sum` = `ffdd0f07…726f` = the retired file and `src/runtime.rs` | `sdk-runtime-sha256.txt` |
| content carry | re-ran `assemble_content.py` after the move: all **154** files byte-identical, nothing added | `sdk-content-carry.log` |
| skills line | `python3 ports/tools/check-skills.py --notes ports/mininggadgets --strict` | green (see below) |

The archive is **163 entries**: `horizon-mod.toml`, `Cargo.toml`, `LICENSE`,
`LICENSE-NOTICE.md`, `README.md`, `uses.json`, `src/{lib,runtime,gadget}.rs`, **91** under
`assets/` and **63** under `data/`. **No `Cargo.lock`** (trap 5), and no retired path.

### Traps this migration hit, or found waiting (new to this port)

1. **The relative `cd` in the brief's command is local-only.** `build-slot.sh run --step
   test` forwards a compile step to the second machine, which syncs the port and runs
   *there*: `bash: line 1: cd: ports/mininggadgets: No such file or directory`. Use
   `BUILD_LOCAL=1` for the SDK ladder (as `naturesaura` did), or drop the `cd` and pass an
   absolute path — not a port defect either way.
2. **`Compound` is `BTreeMap<JavaString, Tag>`, and `map.get(&str)` does not compile.**
   `Tag::get(&str)` exists, so a read of a compound's own key must go through
   `data.get(&KEY.into())`. This hit the *tests* first (`expected &JavaString, found
   &str`), which is the cheap place for it to hit.
3. **`Flow::Cancel` does not by itself stop the item's use.** `right_click_block`'s
   `cancellation_result` defaults to `Pass`, which "goes on to the item's own use" — with
   the gadget's `ItemPart::use_item` in place that is a **second shot per click**. Set
   `Success` (or `Fail`) before returning `Cancel`.
4. **A player's `body_yaw` is `None`.** `entity_body_yaw` reads `yBodyRot`, which Horizon
   does not keep for a player ("a player's body trails its head, so its facing yaw would be
   wrong"); `head_yaw` is the player's `getYRot`, which is what `Direction.fromYRot` wants.
5. **`ClipHit.face` is a `BlockFace` enum, not a vector.** The pure plane rules take
   `[i32; 3]`; one match turns `Up/Down/North/…` into `Direction`'s normal. `face_of` in
   `runtime.rs` is no longer needed by the glue and stays as tested public API.
6. **`HostBlockStates::block_states()` is an extension trait, not a host area.** `Host`'s
   supertraits do not bring it into scope, so `use mod_api::HostBlockStates;` is required
   (`no method named block_states ... items from traits can only be used if the trait is
   in scope`). `PlayerRef::game_mode`/`is_spectator` and `LivingRef::effects` are handle
   methods, and `player_game_mode` is **not** on a host trait a mod can name (it is a
   backend method).
7. **`host.players()` is the services list, which has no `player(uuid)`.** The handle-to-
   ref lookup is `host.player(uuid)` (`PlayersHost`); `players()` gives `acting_player`,
   `player_by_name` and `server_players` only.
8. **`ItemPlace::edit` is the right write for a stack with sibling keys.** `exchange`
   replaces a resource; `edit` mutates the stack in place (item and count kept) and
   journals in the caller's transaction — which is what lets the charge and the upgrade
   list live in the same `minecraft:custom_data` compound and survive each other.
9. **`Compound::remove` and `Tag::compound` need the `Into` form.** `data.remove(&KEY.into())`
   drops a key (the `!minecraft:custom_data` patch removes the whole component), and
   `Tag::compound([(KEY, tag)])` builds a nested one; `format!` must be turned into `&str`
   first (`removal.as_str().into()`), since `From<String>` is not implemented.
10. **The root is packed, the rest is not.** The build packs `horizon-mod.toml`,
    `Cargo.toml`, `README.md`, `LICENSE*` and `uses.json` beside `src/`, `assets/` and
    `data/`; `CONTENT.md`, `FINDINGS.md`, `notes.md` and `tools/` stay in the port (they
    are not rejected, just not packed). `LICENSE-NOTICE.md` had to be written: the port
    only had `LICENSE`, and the package must carry both.
11. **A stale `README.md` describes the retired layout.** It is *inside* the package, so it
    was rewritten before the first packaging build rather than after (it named `mixins/`,
    `compatibility.json` and `content/`).
12. **`assemble_content.py` wrote a `content/` folder.** Its `CONTENT` is the package root
    now; re-running it is the cheapest proof that the carry did not drift (154/154 files
    byte-identical). Its old file count printed every file under the port (2,539) because
    it globbed the root — it counts `assets/`+`data/` only now.
13. **`cargo fmt` must not touch `runtime.rs`.** `cargo fmt` (never `--all`: that formats
    the fetched SDK) rewrote only `src/lib.rs`'s signature wrapping; `cmp` against the
    retired file was re-checked after it, and again through `unzip -p`.
14. **The e2e has no default game any more.** `tools/horizon.py build` produced a game with
    the bundle compiled in, a shape that no longer loads; `GAME=` is now required and comes
    from `horizon-launcher native-build … --trust-native-code`, which is not installed
    here (trap 15 of `imfast`, again).

### Gaps after the migration

Everything in the 0.1.0 slice boundary still stands (the held-use trigger, the renderblock
ghost, the client beam/particles/sounds, the settings and filter screens, the Modification
Table, magnet/freezing/light placer/void junk, battery capacity, and the blocks and
advancements not carried). Added or sharpened by this format:

1. **The in-game leg landed with 0.2.1.** `ports/tools/launcher-game.sh run mininggadgets` →
   `PASS` + `EXIT:0`, a control leg (`EXIT:1`) and a selftest (`EXIT:1`) in
   `ports/_shared/evidence/mininggadgets-e2e/`; the 0.2.0 package had never been run. The
   scenario now launches in **survival** (the player-authorized break drops nothing in
   creative, and the drops are what phase A counts) and charges its phases with the port's
   own commands. See `## Review fixes (2026-11-18)`.
2. **An adventure player's shot is refused.** 0.1.0 checked `game.block_action_restricted`,
   which honoured the held stack's `minecraft:can_break` predicate. The pin exposes no read
   of that predicate (`may_use_item_at` is the *placing* check), so the port refuses
   adventure players outright. Stricter than upstream, never looser; it becomes faithfully
   permissive the day a `can_break` read exists.
3. **The door filter is an id suffix.** Upstream's `DoorBlock` class test is now
   `id.ends_with("_door")`: every vanilla door matches, a modded door whose id does not
   ends with `_door` would be mined. `Candidate.door` is still the field the pure rules test.
4. **`/mininggadgets` needs a player.** `run_mod_command` answers "Hold a Mining Gadget
   first." when the source is not a player (a console or command block has no held gadget);
   0.1.0 ran every command in the acting player's state and had no such case to answer.
5. **The client half is still absent.** The air use and the block click are handled on both
   sides (the client cancels with `Success`, the server does the world work), but no beam,
   particles or sound is drawn, as before.
6. **An item-place write on a creative hand is a no-op.** The engine treats a creative hand
   as infinite materials (`forInfiniteMaterials`): `ItemPlace::edit` exchanges the stack with
   itself and gives it back unchanged, so a charge written that way in creative read back as
   0. `GadgetEnergy::move_to` writes the gadget's inventory slot instead (the in-game leg
   proves the charge survives), and the held-gadget charge drains in creative as it should.
   Other places still use `ItemPlace::edit`.
7. **The silk/fortune upgrades no longer change the loot.** The laser's break is now the
   player-authorized `PlayerRef::destroy_block` (the review's requirement), and that path
   rolls the loot for the **held item** and takes no tool argument, so the 0.1.0 `tempTool`
   (`minecraft:silk_touch` / `minecraft:fortune` on a throwaway gadget copy) is gone. The
   upgrades still cost their FE and are listed; their drop effect is what the pin cannot
   express. Restoring it needs a `player_destroy_block_with(player, pos, tool)` helper (an
   API request), or a `block_drops` reimplementation of vanilla's loot rules, which this
   slice does not attempt. Recorded rather than hidden: a silk/fortune gadget now mines the
   same drops as a plain one.
8. **The gadget now carries `minecraft:tool`.** The player-authorized break rolls the loot
   for the held stack, and without a tool component stone dropped nothing (no "correct tool
   for drops"). The three gadget items declare rules for `#minecraft:mineable/pickaxe`,
   `/axe` and `/shovel` with `correct_for_drops: true`, `speed: 1.0` (so the gadget is not a
   fast hand-pick) and `damage_per_block: 0` (its damage value is the charge bar).

`## Upstream defects fixed`: none found in this migration. The 2026-11-11 review repairs
(spectator/adventure break rules, the pre-block click route, Haste's amplifier) are carried
forward in the new glue and are the reason traps 3 and 6 exist here.

## Review fixes (2026-11-18)

Review: `var/review/1251-mininggadgets.md` (source review of the 0.2.0 package; work done 2026-11-19).

| Finding (`file:line`) | What a player could do | Fix | Test that pins it |
|---|---|---|---|
| `src/gadget.rs:535` — the laser used the **actor-free** `Level.destroyBlock` after a mode-only check, so its extra targets and its air-use ray had no per-target spawn-protection check | shoot at a protected area (a dedicated server's spawn protection) and the plane's outer blocks broke anyway | every target now goes through **`PlayerRef::destroy_block`** — the player's own break, as a vein miner uses it — which enforces the player's checks per target (spawn protection, game-master permission, an unloaded chunk). `may_break` adds the refusals a mod can decide *before* energy is spent: spectator/adventure, a game-master block without `can_use_game_master_blocks`, and a target outside `level.world_border`. A target the break still refuses costs nothing (the charge is returned) | `the_game_master_blocks_are_the_ones_horizon_guards` (the pure list) plus the in-game phase **H**: in survival a shot at a command block leaves it and pays nothing while the ordinary block beside it breaks for 200 FE — on 0.2.0 the actor-free path removed it |
| `src/gadget.rs:577` — the block-click hook fired the laser **before** Horizon's item cooldown check, so repeated charged shots inside the cooldown the shot sets were free | click twice quickly and mine twice for one cooldown | `fire` checks `player.has_item_cooldown(host, group)` first (`on_cooldown`), so both routes (the block click and the air ray) obey the cooldown before energy or a block moves | in-game phase **G**: obsidian (187-tick cooldown) — the next click inside it broke nothing and paid nothing, and the shot after it fired for 200 FE |

The in-game leg also caught two things 0.2.0 never ran into: the charge never persisted (gap 6,
fixed in `move_to`), and the authorized break dropped nothing (gap 8, fixed with the tool
component). Both are recorded above.

Ladder (each step in one slot lease, `BUILD_LOCAL=1`, `CARGO_INCREMENTAL=0`):

| Step | Result |
|---|---|
| `cargo test` | **35 passed**, 0 failed |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | exit 0 / exit 0, 0 warnings |
| `cargo horizon-mod build` ×2 (`rm -f Cargo.lock` first) | `cmp` byte-identical, SHA-256 `5d541f77…907d` |
| `cargo horizon-mod check mininggadgets.hmod` | exit 0 — `native-mod`, `native-1/0b14f8a…/e59da90…`, for 26.3 |
| `cargo horizon-mod fits mininggadgets.hmod --build nightly` | exit 0 — `6d765e0  fits` |
| in-game (`launcher-game.sh run mininggadgets`) | **PASS + `EXIT:0`** — phases A–F as before, plus G (cooldown) and H (game-master block) |
| control (`GAME=$CONTROL_GAME`) | **FAIL + `EXIT:1`** — `this game does not know mininggadgets:mininggadget` |
| selftest (`SELFTEST=1`) | **FAIL + `EXIT:1`** — `the buffer is 9800 FE, expected 9700` |
| `check-e2e-logs.py mininggadgets-e2e --strict` | `logs=3 ok=3 missing-exit=0 bad-exit=0` |

| Item | Before | After |
|---|---|---|
| package | `mininggadgets.hmod` 134,354 B (0.2.0) | **`mininggadgets.hmod` 135,765 B `5d541f77e7bcfbb2e895b70a96cf17232f67a4da8d1c78bf8629badbc62a907d` (0.2.1)** |


### Changelog for the resubmission (supersedes #833)

> Supersedes **#833**, closed on 2026-11-18 because Horizon retired the `.hnmod` container
> (#16941; PR #17992 cleans up the old files). **0.2.0** is the flat SDK package:
> `api = "0.2"`, `[native]` pinned to nightly `0b14f8acfd97fa2c750e42795249dcc981178ca4`
> and mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, for 26.3. The seven old
> injections became three typed hooks (`right_click_block`, `component_types`,
> `register_commands`) plus `run_mod_command`, an item Part (the air use and the tooltip)
> and a declared `Capabilities.Energy.ITEM` buffer; the content half now travels in the
> same package instead of an embedded `.hmod`; `src/runtime.rs` and its 24 tests are
> unchanged, byte for byte. Package: 163 entries, **134,354 B**, sha256
> `a1ce0b813ed603ea508d69fbd46f140fc54574aef19608171e2c13f0d72b984d`; `check` and `fits`
> exit 0; two builds hash identically.
>
> **0.2.1 — the source review's two findings, fixed and proved in game.** The laser now breaks
> every target through the **player-authorized** path (`PlayerRef::destroy_block`) with the
> refusals a mod can check before spending energy (spectator/adventure, game-master blocks,
> the world border), and the shot's **item cooldown is enforced** on the block-click route
> before energy or a block moves. `GadgetEnergy::move_to` writes the held gadget's slot (an
> item-place edit is a no-op on a creative hand), the three gadgets declare `minecraft:tool`
> so the authorized break drops what a tool would, and the cooldown/game-master phases are
> in the in-game leg: `PASS` + `EXIT:0`, a control leg and a selftest at `EXIT:1`. Package:
> **135,765 B**, sha256
> `5d541f77e7bcfbb2e895b70a96cf17232f67a4da8d1c78bf8629badbc62a907d`. The silk/fortune
> upgrades lose their drop effect on the authorized path (gap 7, an API limitation).

### Publication route (campaign ruling 2026-11-18)

The submission form is gone; publishing is `horizon-rust/horizon-mods#1147` — the artifact
is attached to a release of the author's own repository under the entry's exact `file`
name, a PR adds the `[[versions]]` record and links the file, and a **maintainer** runs
`scripts/stage.sh` (a red `check` before that is the expected `fetch.sh` failure). The
orchestrator's `python3 ports/tools/publish-ready.py mininggadgets` does the bookkeeping;
this job owns no submission. The port stays **local-only until the maintainer approves**
(rank 0 MIT; approval not yet given for 0.2.0).

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

## Recut 0b14f8a to 7ec3f5b (0.2.2, 2026-12-15)

Recut-only slice at campaign pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` +
mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.109. The brief file still
names the retired `11cd443` pin in its Step 0 and SDK-base lines; its Context line and
AGENTS.md campaign pin supersede those with `7ec3f5b`, and this slice used `7ec3f5b`
throughout. Evidence: `ports/_shared/evidence/mininggadgets/repin-7ec3f5b/` (gate log
written before any edit) and `ports/_shared/evidence/mininggadgets-e2e/` recut copies.

### Repin audit FIRST (verdicts per surface)

Script and log: `repin-7ec3f5b/repin_audit.py`, `repin-audit.log` (EXIT:0). All 347
entries of the frozen 0.2.1 `uses.json` (made_for `0b14f8a...`) match by id and hash
against the recursively expanded surfaces at all three pins: capability 3, handle 103,
hook 23, macro 2, method 27, part 5, trait 19, type 165 — present-identical 347,
hash-diff 0, missing 0 at `0b14f8a`, at `11cd443`, and at `7ec3f5b`. Section census
across the two hops: hooks 749 to 819 to 854; traits 215 to 231 to 244; handles 1765
to 1930 to 2031; functions 63 to 68 to 70; types 1647 to 1834 to 1934; macros 4, parts
6, capabilities 12 unchanged; behaviours 2 to 3 to 3. `package_format` 6 and
`content_api` "0.2" unchanged at every pin.

Enumerated breaking subset touched: none. Zero uses hits and zero `src/` grep hits for
`entity_inside`, `living_breathe`, `server_list_ping`, `Block.scaffolding_collision`,
`Block.attachment_direction`, `GeneralEntityCategory`, `SceneBlock.light`,
`SpecialModelPart.item_transform`, `PoseOp`, or `Datapack`. Verdict: runtime carry-over,
no glue adaptation. `src/runtime.rs` (ffdd0f07...726f), `src/gadget.rs`
(c06d3bb4...cdd7) and `src/lib.rs` (e62e2642...ae410) are byte-identical before and
after; the `cargo horizon-mod check` and the launcher compile at the new pin are the
proof for the indirect `type:Block` exposure.

Registry main verified via the GitLab API (project 89912220,
`mods/mininggadgets.toml` at main, saved as `registry-main-mininggadgets.toml`):
`kind = "native-mod"`, owners `["AdLf0208"]`, license MIT, single version 0.2.1
published 2026-11-10 with sha256 5d541f77...907d, byte-identical to the frozen package.
Bump target 0.2.2 is unused; the next publication is an Update (orchestrator only —
this slice touched no registry entry and published nothing).

Manifest flip (before to after): `horizon-mod.toml` version 0.2.1 to 0.2.2 and
`[native] horizon` `0b14f8ac...` to `7ec3f5b46c...` (mixins pin unchanged, already
`e59da909...`); `Cargo.toml` version 0.2.1 to 0.2.2. Harness-only flips:
`tools/e2e.sh` PIN_BIN default `horizon-11cd443` to `horizon-7ec3f5b`, and the stale
`.horizon/sdk` restaged from `ports/_shared/sdk/7ec3f5b/`. No other file changed.

### Package (before/after)

- Before (frozen): 0.2.1, 135765 B, sha256
  `5d541f77e7bcfbb2e895b70a96cf17232f67a4da8d1c78bf8629badbc62a907d`, 163 entries,
  at `0b14f8a`.
- After: 0.2.2, 135767 B, sha256
  `f6e6239449f891092c33d7752efcae597afce3710073d86913e397fee606e8ab`, 163 entries,
  at `7ec3f5b`. Built twice forwarded, byte-identical (`cmp` clean, no `Cargo.lock`
  packed).

### Ladder (forwarded first per step; queue state recorded in gate log)

Queue at decision time: local slots 5/5 running with a deep waiting list, no orphan
mininggadgets lease, so compile steps forwarded (BUILD_LOCAL unset, bare
`cargo horizon-mod` from PATH). Forwarded green: unit test **35 passed** 0 failed,
clippy exit 0 with 0 warnings (`--all-targets --offline -- -D warnings`), fmt
`cargo fmt -- --check` exit 0, package build x2 byte-identical, `cargo horizon-mod
check` exit 0 (`native-mod, native-1/7ec3f5b.../e59da909..., for 26.3`, 135767 bytes,
sha256 f6e62394...e8ab), `fits` full-hash `7ec3f5b  made for` exit 0. One forwarded
verify attempt with a wrong relative path failed EXIT:2 (cwd form only); the corrected
forwarded `verify-sdk-package.py mininggadgets` then passed 1/1 EXIT:0 (tests line
35 passed). No scoped-local compile step was needed or used.

Launcher game build: forwarded twice, EXIT:7 both times (far-side installed Nightly
is not 7ec3f5b and has no Minecraft 26.3 install; known gap, an orchestrator task).
One scoped-local released-launcher attempt was terminated while still a waiter
(held no lease, EXIT:143 in `launcher-build-released.log`) and was not re-issued
after the orchestrator audit redirected this leg forwarded-first. The exact build
step having failed forwarded fresh twice in this slice, the scoped-local leg used
`HORIZON_LAUNCHER_OVERRIDE=ports/_shared/bin/launcher-pinbuilt-7ec3f5b/horizon-launcher`
(release 0.2.109 bypassed, logged in `launcher-build.log`): game
`native-7ec3f5b-2156d01acd2f`, `Compiling mininggadgets (1 of 1)`, mods=[mininggadgets
0.2.2]. Forwarded e2e attempts for both legs failed fresh (PASS leg
`EXPORT_BUILD_EXIT:7` then EXIT:127 on the first cwd form; SELFTEST leg
EXPORT_BUILD_EXIT:7, no exported game far-side, EXIT:1) and are kept in
`e2e-forwarded.log` and `e2e-selftest-forwarded.log` (the latter gained a disclosed
recap FAIL line after the run so the log checker's verdict rule reads it).

### In-game re-proof on the new bytes (full existing scenario, unchanged)

Default leg `e2e-pass.log` **PASS + EXIT:0**, every parsed leg exact as the harness
defines: charge line `Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1,
upgrades empty`; A stone 202,101,0 to `minecraft:air` with cobblestone 1 and buffer
9800; B chest stays `minecraft:chest` at 9800; C bedrock stays at 9800; D size_1 plus
range 3 mines all 9 cells of the aimed face, cobblestone 9, buffer 8200; E at 300 FE
the centre cell stays stone and the buffer stays 300; F at 0 FE dirt stays dirt;
G obsidian shot to air at 9800, a second click inside the 187-tick cooldown leaves
stone at 203,101,-3 and pays nothing, after the cooldown it breaks at 9600; H in
survival the command block at 204,101,-3 stays at 10000 FE while the ordinary stone
at 204,101,-4 breaks at 9800. Control leg inside the same run: on the unmodded game
the parsed mininggadgets item selection is `[]` (log line `items: none`).
SELFTEST leg `e2e-selftest.log` **FAIL + EXIT:1** at phase A with the exact line
`the buffer is 9800 FE, expected 9700`. No screenshot leg exists in this harness
(headless scenario; no visual claim made). Behaviour and coverage rows are unchanged
from the 0.2.1 record above — this slice re-proved the same scenario on the new
bytes and changed no behaviour. The gap list above stands unchanged.

### Changelog for 0.2.2

Recut of 0.2.1 at Horizon 7ec3f5b46c2cd06bff377e8080bffef3e7edff19 (mixins
e59da909 unchanged, api 0.2, game 26.3). All 347 API uses of the frozen package are
present with identical hashes at the new pin and the enumerated breaking subset is
not touched, so `src/` carries over byte-identical with no glue adaptation. The full
in-game scenario (laser plane, per-block FE, cooldown enforcement, game-master
refusal, unmodded control) was re-run green on the new bytes: PASS EXIT:0, SELFTEST
EXIT:1. Package: 163 entries, 135767 B, sha256
f6e6239449f891092c33d7752efcae597afce3710073d86913e397fee606e8ab.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Battery upgrade capacity (gap line above: "The battery upgrades do not enlarge the
buffer", deviations item 7 of slice 1). First read the tier capacities from upstream
`UpgradeBatteryLevels` (FINDINGS.md names the file; only the 1,000,000 base is
recorded there), then make the installed battery tier enlarge the gadget buffer.
Fits the `deep` tier item-component shape this port already uses. Concrete assertion:
install `battery_1` with `ctl chat "/mininggadgets upgrade battery_1"`, then the parsed
`/mininggadgets info` line shows the tier-1 capacity as the `/MAX FE` denominator
(not 1000000) and setting energy above 1000000 reads back; the no-battery control
stays at 1000000; `SELFTEST=1` inverts the expected denominator and must FAIL EXIT:1.

## Battery upgrade capacity (0.2.3, 2026-12-15)

Deviations item 7 is fixed for capacities: the installed battery tier now sets the
gadget buffer's capacity everywhere the base 1,000,000 was hardcoded. Evidence:
`ports/_shared/evidence/mininggadgets/batteryupgrade/` (gate log first, then the
ladder and the in-game legs). Upstream was re-read at tag v1.18.8
(`37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, clone deleted after the gate log).

### Tier table (upstream cites, defaults)

| Tier | Upgrade name | Item id | Capacity (default) | Upstream source |
|---|---|---|---:|---|
| 0 (none) | — | — | 1000000 | `UpgradeBatteryLevels.java:15` = `Config.MININGGADGET_MAXPOWER`, `Config.java:66-67` (maxPower 1000000) |
| 1 | battery_1 | upgrade_battery_1 | 2000000 | `UpgradeBatteryLevels.java:16` = `UPGRADECOST_BATTERY1`, `Config.java:100-101` (battery1 2000000) |
| 2 | battery_2 | upgrade_battery_2 | 5000000 | `UpgradeBatteryLevels.java:17` = `UPGRADECOST_BATTERY2`, `Config.java:102-103` (battery2 5000000) |
| 3 | battery_3 | upgrade_battery_3 | 10000000 | `UpgradeBatteryLevels.java:18` = `UPGRADECOST_BATTERY3`, `Config.java:104-105` (battery3 10000000) |
| 4 | battery_creative | upgrade_battery_creative | 2147483647 (Integer.MAX_VALUE) | `UpgradeBatteryLevels.java:19` |

Item ids: `Registration.java:92-95`. Names and tiers: `Upgrade.java:44-47` (cost per
block 0 for every battery). Application semantics: `ModificationTableCommands.java`
insertButton lines 57-67 call `updatedMaxEnergy(power.getPower())` and set the battery
tier; lines 35-36 refuse a card whose base name is already installed
(`UpgradeTools.java:188-190`, base-name match), so exactly one battery tier exists at a
time and tiers never stack or add. `EnergyStorageItemstack.java:28-35`
(`updatedMaxEnergy`) replaces the capacity outright and clamps stored energy to the
new max. Extract (`ModificationTableCommands.java:107-112`) restores tier 0 and the
base capacity. The tooltip reads stored and max from the capability
(`MiningGadget.java:157`) and the bar reads the stored/max ratio (line 106).

### What the port does (0.2.3)

- `runtime::capacity(upgrades)` is the pure tier rule (active battery tier; inactive
  or absent is the base). `runtime::bar_damage_for(energy, capacity)` scales the bar
  into the item's fixed 1,000,000 damage range; at the base capacity it equals the
  old `bar_damage`.
- Every former `MAX_ENERGY` clamp and denominator now derives the capacity from the
  same stack's upgrades: `energy_of` and `apply_energy` clamps, `Sight::line`
  denominator, the tooltip denominator, `GadgetEnergy::capacity` (plus insert and
  extract clamps), the `/mininggadgets energy` clamp and its reply denominator.
  `set_energy` now answers `(energy, capacity)` to the command reply.
- Stacking: unchanged refusal. The port's existing base-name duplicate guard in
  `add_upgrade` refuses `battery_2` while `battery_1` is installed, matching upstream,
  and `clear` restores the base capacity (reads clamp stored energy to the base, as
  upstream's `updatedMaxEnergy` min-clamp shows).
- Scope per tier: the pure capacity rule and all wiring cover tiers 1-4; the in-game
  proof exercises tier 1, the no-battery control, the stacking refusal and clear.
  Creative fill-on-install (upstream lines 62-64: a creative battery fills the buffer
  when inserted) is **not** implemented in 0.2.3 — recorded as the remaining battery
  gap (**closed in 0.2.17**; see the creative battery section at the end).
  Creative cost-free firing (`cost_per_block` tier 4) predates this slice.

### TDD and ladder

Red first, forwarded (`test-red.log`): the three new battery tests failed (capacity
tiers, bar scaling, gadget clamp/info) with the 35 baseline tests still passing
(36 passed, 3 failed under the stub). Green: **39 passed**, 0 failed. Clippy
`--all-targets --offline -- -D warnings` exit 0 forwarded; fmt `--check` exit 0
forwarded (one formatting fix in the new test); package build x2 forwarded
byte-identical; `cargo horizon-mod check` exit 0 (`native-mod`,
`native-1/7ec3f5b46c2cd06bff377e8080bffef3e7edff19/e59da9094f0c2fdda6c627fe9eff22dec6a906f0`,
for 26.3); `fits` full-hash `7ec3f5b made for` exit 0; `verify-sdk-package.py` 1/1
(forwarded and fresh local, tests line 39 passed). Queue at decisions: local slots
saturated (5/5, 17 waiting at gate time), so every compile step forwarded first.
Launcher build forwarded EXIT:7 fresh (far-side Nightly not 7ec3f5b); the game was
built scoped-local with the logged pin-built override
(`native-7ec3f5b-fd73164c999a`, `Compiling mininggadgets (1 of 1)`, 0.2.3). Forwarded
e2e attempts for both legs failed fresh at the far-side export build
(`EXPORT_BUILD_EXIT:7`, EXIT:1) and are kept as `e2e-forwarded.log` and
`e2e-selftest-forwarded.log` (the latter gained a disclosed recap FAIL line).

### In-game proof (new bytes, phases I then A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0**: no-battery control denominator parsed
exact `capacity: 1000000 FE`; `ctl chat "/mininggadgets upgrade battery_1"` reply
parsed exact `Mining Gadget upgrades: battery_1, per block 200, range 1 of 1.`;
denominator then exact `capacity: 2000000 FE` (not 1000000); energy set to 1500000
reads back exact (`buffer: 1500000 FE`, denominator still 2000000); stacking attempt
reply parsed exact `The gadget already has battery_2.` with the denominator unchanged
at 2000000; `upgrade clear` restores `buffer: 10000 FE` and `capacity: 1000000 FE`.
Phases A-H then run green unchanged (9800 / chest / bedrock / 8200 with 9 cobblestone
/ 300 / 0 / cooldown 9800-9800-9600 / command block 10000 and ordinary stone 9800),
and the unmodded control leg reads `items: none`. SELFTEST leg **FAIL + EXIT:1** at
phase I: `the capacity denominator is 2000000 FE, expected 1000000`, naming the
observed tier-1 denominator (the charge line in the same log reads
`10000/2000000 FE ... upgrades battery_1`). Coverage: battery capacity rows for
tiers 1-4 are `tested` at unit level for every tier and in game for tier 1 plus the
control, refusal and clear; creative fill-on-install is `not ported` (recorded
above); all pre-existing coverage rows stand re-proven by phases A-H.

### Changelog for 0.2.3

Battery upgrades now enlarge the gadget buffer. The capacity follows the installed
battery tier (tier 1: 2000000 FE, tier 2: 5000000 FE, tier 3: 10000000 FE, creative:
2147483647 FE; no battery: 1000000 FE), replacing the base buffer rather than adding
to it, exactly as upstream's `updatedMaxEnergy` does. The info and tooltip
denominators, the energy capability's capacity and clamps, the energy command's
clamp and reply, and the charge bar all derive from the installed tier. A second
battery tier is refused while one is installed, as upstream refuses it. Proved in
game on the new bytes: tier-1 denominator and a 1500000 FE charge above the base
buffer read back exact, the refusal and the no-battery control are exact, phases
A-H and the unmodded control stay green, and SELFTEST fails naming the observed
denominator. Package: 163 entries, 136759 B, sha256
568c8b781feadd9d73a0f7d1adba6343353a6173c999707b98e6bb1ae20b2b81.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Magnet upgrade effect (gap line: deviations item 5, "Magnet (drops go to the
inventory)"). Gate first whether the pin at 7ec3f5b can intercept block-break drops
for the firing player (a `block_drops` style surface or a player-authorized break
result); absent that, close as blocked with the symbol named. Fits the `deep` tier
(host hook reads). Concrete assertion if expressible: with `magnet` active, firing
at one stone in survival leaves the ground item count at 0 and the parsed
`ctl inventory` cobblestone count at +1 for 200 FE (plus magnet's 25 FE per block);
the inactive control drops the cobblestone on the ground instead; `SELFTEST=1`
inverts the inventory expectation and must FAIL EXIT:1.

## Magnet upgrade effect (0.2.4, 2026-12-15)

Deviations item 5 is fixed for the magnet: a laser break with the magnet
installed routes its drops (and experience) to the firing player instead of
the ground. Evidence: `ports/_shared/evidence/mininggadgets/magnet/` (gate log
first). Upstream was re-read at tag v1.18.8 `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`
(clone deleted after the gate log); the pin surface was measured in the 7ec3f5b
SDK at the same gate.

### Gate cites and cost derivation

- Identity: `Upgrade.MAGNET("magnet", Registration.MAGNET, …)` at
  `common/items/upgrade/Upgrade.java:31`; item id `upgrade_magnet` at
  `setup/Registration.java:80`. Flat upgrade (no tier), already known to the
  port's command route.
- Cost, re-derived from source (not assumed): baseCost default 200
  (`Config.java:68-69`) + upgradeMagnet default 25 (`Config.java:76-77`,
  "Cost per block for Magnet upgrade"), wired at `Upgrade.java:31`. Total with
  magnet active: **225 FE per block** — and the port already charged it
  (`upgrade_cost` magnet 25 at `runtime.rs`, summed by `cost_per_block`); this
  slice adds the drop routing only. A creative battery still makes it 0.
- Upstream mechanics: `common/tiles/RenderBlockTileEntity.java:457` builds the
  drops with `Block.getDrops(..., player, tempTool)`; line 461 computes
  magnetMode from the gadget's stored upgrades; lines 464-472 give each drop to
  `player.addItem(drop)` in magnet mode (an `ItemEntityPickupEvent.Pre` can
  veto pickup) and `Block.popResource` on the ground when not magnet or when
  `addItem` reports no room; lines 476-484 grant experience to the player in
  magnet mode instead of popping an orb. Full inventory therefore leaves the
  remainder on the ground at the block.
- Pin surfaces (7ec3f5b): `Hooks::block_drops` (`hook:block_drops`, server)
  receives dimension, pos, state, breaker player UUID, tool stack and a mutable
  drops list plus experience, before anything spawns — but it runs inside a
  level write that writes nothing, so the inventory cannot be written there.
  `Hooks::server_tick` is the deferred drain point (the same pattern
  `rftoolsutility` uses for its swap queue). `PlayerRef::give_stack` is `/give`
  semantics in the engine: matching stacks fill, then empty slots, and what
  does not fit is thrown at the player's feet — upstream's full-inventory
  remainder behaviour. `PlayerRef::give_experience_points` grants the routed
  experience at drain. An offline breaker gets the stacks back via
  `LevelRef::spawn_item` at the recorded position and dimension.

### What the port does (0.2.4)

- `gadget::on_block_drops` (from `Hooks::block_drops`): only when the tool is
  one of the three gadget items (keys captured at `register`, since the level
  host answers no item-id reads) **and** its stored upgrades have the magnet
  active (`runtime::magnet_active`) does the hook take the drops: the stacks
  and the experience value move into a static pending queue, the event's
  experience is zeroed so no orb spawns, and the drained list spawns nothing.
  Every other break (hand breaks, other tools, gadgets without the magnet,
  level-side breaks with no breaker) returns untouched vanilla drops.
- `gadget::drain_magnet` (from `Hooks::server_tick`): each queued entry gives
  its stacks with `give_stack` and its experience with
  `give_experience_points` to the firing player; a player who has left gets
  the stacks spawned back at the recorded block position. The queue drains
  once, in order (unit-tested).
- Route timing is the recorded deviation: drops arrive within a tick of the
  break instead of instantly, and an overflow remainder is thrown at the
  player's feet (`/give` semantics) instead of at the block. Upstream's
  pickup-event veto has no pin counterpart used here. Silk/fortune drop
  shaping (gap 7) and creative fill-on-install (battery section) are
  unchanged: this slice routes whatever drops the authorized break built.

### TDD and ladder

Red first, forwarded (`test-red.log`): 40 passed, 2 failed — the new
`magnet_active` rule and the queue drain failed under stubs, the 39 baseline
tests (including the battery A-I pins and the pre-existing magnet cost)
intact; the cost pin test passed already because the 225 FE price predates
this slice. Green: **42 passed**, 0 failed. One clippy unit-arg error in the
first drain draft was fixed to block form; clippy `--all-targets --offline
-- -D warnings` exit 0 forwarded; fmt `--check` exit 0 forwarded. Package
build x2 forwarded byte-identical; `cargo horizon-mod check` exit 0
(`native-mod`, `native-1/7ec3f5b…/e59da909…`, for 26.3); `fits` full-hash
`7ec3f5b made for` exit 0; `verify-sdk-package.py` 1/1 forwarded and fresh
local (tests line 42 passed after the final top-level log refresh). Queue at
decisions: local slots saturated (5/5, 15 waiting at gate), so every compile
step forwarded first. Launcher build forwarded EXIT:7 fresh (far-side Nightly
not 7ec3f5b); the game was built scoped-local with the logged pin-built
override (`native-7ec3f5b-35eb23f71a0a`, `Compiling mininggadgets (1 of 1)`,
0.2.4) — per the brief's proven pattern, noting AGENTS.md moved the released
launcher to 0.2.110 (calls-tolerant) mid-slice. Forwarded e2e attempts for
both legs failed fresh at the far-side export build and are kept as
`e2e-forwarded.log` and `e2e-selftest-forwarded.log` (the latter gained a
disclosed recap FAIL line). Tier G skipped: this brief lists GitHub read-only
and names no workflow.

### In-game proof (new bytes, phase J then I and A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0**: inactive control — stone breaks,
parsed ground cobblestone **1**, parsed inventory cobblestone **0**, buffer
10000 to 9800 (delta 200 exact). Magnet installed through the command route,
reply parsed exact `Mining Gadget upgrades: magnet, per block 225, range 1 of
1.`; the same stone break then reads ground cobblestone **0**, inventory
cobblestone **+1**, buffer 10000 to **9775** (delta 225 exact, quoted in the
log). Clear restores the base price for the following phases. Battery phase I
(denominator 1000000 control, battery_1 reply, 2000000 denominator, 1500000
reads back, stacking refusal, clear), phases A-H (9800; chest; bedrock; 8200
with 9 cobblestone; 300; 0; cooldown; command block) and the unmodded control
(`items: none`) all stay green in the same run. SELFTEST leg **FAIL + EXIT:1**
at phase J: `magnet: 1 cobblestone in the inventory, expected 0`, naming the
observed count. Coverage: magnet active routing `tested` (tier-free flat
upgrade), inactive control `tested`, full-inventory remainder is engine
`/give` overflow behaviour (unit queue edge + the documented give_stack
semantics; not driven to a full inventory in game), freezing, light placer
and void junk remain `not ported` per the deviations list.

### Changelog for 0.2.4

The magnet upgrade now collects its drops. With the magnet installed, every
block the laser breaks gives its drops and experience straight to the firing
player's inventory (within a tick), at the magnet's own price of 25 FE per
block on top of the 200 FE base — 225 FE per block in total, which the gadget
already charged. What does not fit in the inventory is thrown at the player's
feet, as upstream leaves the remainder on the ground. Without the magnet (or
with any other tool) drops fall exactly as before. Proved in game: ground 0
and inventory +1 at 225 FE with the magnet, ground 1 and inventory unchanged
at 200 FE without it, SELFTEST failing on the observed inventory count, and
the battery and laser phases unchanged. Package: 163 entries, 140375 B,
sha256 29c7df8fa5358ea84d607c2bb6f24492061b45a269007ec34ec67d22d7164250.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Void Junk upgrade effect (gap line: deviations item 5 remainder, "Void Junk").
The `block_drops` surface this slice proved is the natural home: gate upstream
`setBlockAllowed` in `RenderBlockTileEntity` (void deletes the drops instead
of spawning them) and its cost (Config upgradeVoid default 10, so 210 FE per
block with base). Fits the same `deep` hook shape. Concrete assertion if
expressible: with `void_junk` active, firing at one stone leaves ground
cobblestone 0 and inventory cobblestone 0 at 210 FE (block still breaks);
the inactive control drops on the ground at 200 FE; magnet+void precedence
follows upstream's stored-upgrade order and is stated at the gate;
`SELFTEST=1` inverts the ground expectation and must FAIL EXIT:1 naming the
observed count.

## Void Junk upgrade (blocked(gadget-filters), 2026-12-15)

Audit close only — no code changed, package stays 0.2.4 (140375 B, sha256
29c7df8fa5358ea84d607c2bb6f24492061b45a269007ec34ec67d22d7164250, re-measured
unchanged). Evidence: `ports/_shared/evidence/mininggadgets/voidjunk/gate.log`.
Upstream was re-read at tag v1.18.8 `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`
(clone deleted after the gate log).

Gate finding: upstream void is **filter-gated**, not a blanket delete.
`RenderBlockTileEntity.setBlockAllowed()` (lines 523-557) leaves
`blockAllowed` true when void is inactive; with void active it recomputes
from the gadget's filter list via the static matcher at lines 66-89, where
an **empty filter list returns true immediately (everything allowed)** and
otherwise any one passing drop (whitelist contains / blacklist misses)
allows the whole block. The filters live in the gadget's 30-slot ghost
inventory (`MiningProperties.getFiltersAsList`, lines 203-211) set through
the settings/filter screens that this port does not carry (deviations
item 3). The port's filters are therefore always empty, under which
upstream void is inert — drops (and magnet routing) proceed normally while
the 210 FE price (baseCost 200 at `Config.java:68-69` + upgradeVoid 10 at
`Config.java:78-79`, wired at `Upgrade.java:30`) is still charged, as the
port already charges today. Cost re-derived at the gate; identity cites:
`Upgrade.java:30`, item `upgrade_void_junk` at `Registration.java:79`,
lang "Voids blocks! (adds filtering too)" at `GeneratorLanguage.java:55`.

Precedence verdict: void is the outer gate. `blockAllowed` wraps the whole
drops/experience block (`RenderBlockTileEntity.java:459`), magnet mode is
consulted only inside it (line 461), and experience handling in void mode
is deletion too — a disallowed block grants no orb and no player experience
(lines 476-484 are inside the gate). So magnet+void with a disallowing
filter yields nothing anywhere at 235 FE (200+25+10); with an allowing
filter (or none) the landed magnet routing applies unchanged. The pin
route itself is proven by the magnet slice (`block_drops` deletion =
drain the vec, queue nothing, zero experience); what is absent is the
trigger surface.

**Blocked: `blocked(gadget-filters)`.** Missing precisely: the gadget
filter list component (ghost inventory) plus its whitelist/blacklist mode
and a way to set them (settings/filter screen, or a harness command writing
the same component as this port's other controls). Unblock condition: a
slice landing that filter surface (component + command or screen +
`ItemStack.matches` semantics) makes void routing a small branch ahead of
the magnet branch in `on_block_drops`, with black/whitelist legs proving
disallow (ground 0, inventory 0, no exp) and allow (magnet routing intact).
No version bump (0.2.5 not created), no changelog; the 0.2.4 package and
all magnet/battery/laser coverage rows stand as-is.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Gadget filter surface (the `blocked(gadget-filters)` unblock condition
above; deviations item 3 remainder, settings/filter screens). Land the
filter list as a component the harness command can write first — e.g.
`/mininggadgets filter add/remove/clear` plus a whitelist toggle — carrying
item ids (and component matching as upstream `ItemStack.matches` does), then
re-derive upstream's matcher (`RenderBlockTileEntity.java:66-89`) in the
pure runtime with unit tests for empty-list allow, whitelist hit/miss and
blacklist hit/miss. Concrete assertion: with a blacklist filter matching
cobblestone and void installed, firing at stone leaves ground 0 and
inventory 0 at 210 FE with no experience orb; the same shot with the filter
cleared drops normally; `SELFTEST=1` inverts the ground expectation and
must FAIL EXIT:1. That slice then unblocks void routing itself.

## Gadget filter surface + void routing (0.2.5, 2026-12-15)

The filter surface landed and void routing with it (scope decision recorded
in the gate log: composition proven, so void is in scope this slice, ending
the `blocked(gadget-filters)` close above). Evidence:
`ports/_shared/evidence/mininggadgets/filtersurface/` (gate log first).
Upstream was re-read at tag v1.18.8 `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`
(clone deleted after the gate log).

### Gate cites and matcher table

Upstream filter system: ghost inventory of 30 slots over the gadget's
`itemstack_handler` component (`MiningProperties.getFiltersAsList:203-211`,
`DataComponentHandler`, `MGDataComponents.java:21`); whitelist boolean
component (`MGDataComponents.java:35`, default **true** at
`MiningProperties.java:137-141`). Write path upstream is the settings/filter
screens (`MiningSettingScreen`, `FilterScreen`/`FilterContainer`); the port
writes the same state through harness commands, as it already does for
upgrades, energy and range. Matcher (`RenderBlockTileEntity.java:66-89`),
re-derived as pure `runtime::block_allowed` + `runtime::drop_route`:

| Case | Upstream | Port rule |
|---|---|---|
| No void active | allow (route by magnet) | `drop_route(false, magnet, _)` → Magnet/Ground |
| Void + empty filters | allow (return true on first drop) | `block_allowed(_, 0, non-empty)` → true |
| Void + no drops | disallow (loop never runs) → false | `block_allowed(_, _, [])` → false |
| Whitelist + a matching drop | allow | any matches → true |
| Whitelist + no match | disallow | all false → false |
| Blacklist + a matching drop only | disallow | all true → false |
| Blacklist + a non-matching drop | allow | any false → true |

Precedence (void gate verdict): void outer, magnet inside
(`RenderBlockTileEntity.java:459/461`); a disallowed break drops nothing
and grants no experience. Cost derivation: baseCost 200
(`Config.java:68-69`) + upgradeVoid 10 (`Config.java:78-79`) = 210 with
void; + upgradeMagnet 25 (`Config.java:76-77`) = 235 with both. Port
`ItemStack.matches` equivalent: same item and same components
(`same_item` + `same_components`, host-free) against the plain stack
`ItemStack::of(filter_key)` — filters resolve to keys at command time
(`ItemsHost::item_key`) into a session cache, since the `block_drops`
level host resolves no item ids. Recorded deviations: filters are plain
stacks only (an upstream ghost stack carrying components matches only
equally-componented drops; the port matches the plain stack); a saved
filter first met after a load matches nothing until the next server tick
resolves it (cache-miss window); settings/filter screens remain unported
(item 3 remainder) behind the equivalent harness commands.

### What landed (0.2.5)

- Component: `mininggadgets:filters` (string id list, absent = empty) and
  `mininggadgets:filter_whitelist` (byte, absent = whitelist) in the
  gadget's `custom_data`, beside upgrades/range/energy.
- Commands (all parsed replies pinned in game): `filter add <item:text>`
  (greedy text carries the colon; unknown item and duplicate refused),
  `filter remove <item:text>`, `filter clear`, `filter list` (readback),
  `filter whitelist` (toggle). Replies name the count and mode.
- Routing: `on_block_drops` now computes the route first — void active and
  matcher disallowing deletes the drops and zeroes experience (nothing
  queues, nothing spawns, no orb); allowed breaks keep the magnet queue or
  plain ground drops exactly as 0.2.4. Unresolved filter ids are noted for
  next-tick resolution in `drain_magnet`.

### TDD and ladder

Red first, forwarded (`test-red.log`): 44 passed, 6 failed (matcher
empty/whitelist/blacklist, precedence route, filter codec round-trip and
mode default under stubs; the 42 baseline intact). Green: **50 passed**.
Clippy `--all-targets --offline -- -D warnings` exit 0 forwarded; fmt
`--check` exit 0 forwarded after applying its hunks locally (forwarded
`cargo fmt` does not pull sources back; the write attempt is
`sdk-fmt-write.log`); package build x2 forwarded byte-identical;
`cargo horizon-mod check` exit 0; `fits` full-hash `7ec3f5b made for`
exit 0; `verify-sdk-package.py` 1/1 forwarded and fresh local (tests line
50 after the final top-level log refresh; the forwarded run reads the
remote's stale 35 line as before). Queue at decisions: local slots
saturated (5/5, 10-17 waiting), so every compile step forwarded first.
Launcher binary per leg (released 0.2.110 primary, per repin): game build —
forwarded released EXIT:7 fresh (far-side Nightly gap), then scoped-local
released attempt 1 EXIT:10 on a shared-instance race (a concurrent
disenchanting_table build took the built-tag scan; mininggadgets itself
compiled as native-7ec3f5b-d7ccc7b0b835), retry EXIT:0 exporting that same
tag, **no pin-built override used anywhere this slice**. E2E legs:
forwarded attempts EXIT:1 at the far-side export build (kept); local legs
on the released-launcher export.

### In-game proof (new bytes, phases K then J, I, A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0**: readback exact `Mining Gadget
filters: empty, mode whitelist.`; void install reply exact `Mining Gadget
upgrades: void_junk, per block 210, range 1 of 1.`; **void inert with empty
filters** — ground cobblestone 1 at buffer 9790 (210 exact, upstream allow
proven in game); add reply exact `Mining Gadget filter added
minecraft:cobblestone (1 filters, whitelist).`; toggle reply exact
`Mining Gadget filter mode: blacklist (1 filters).`; readback exact
`Mining Gadget filters: minecraft:cobblestone, mode blacklist.`;
**voided break exact** — block air, ground 0, inventory 0, buffer 9790 (no
exp leg: stone grants none and the Void branch zeroes experience by
construction, unit-covered by the route rule); precedence reply exact
`Mining Gadget upgrades: void_junk, magnet, per block 235, range 1 of 1.`
and the magnet+void break still voids at buffer 9765 (235 exact);
filter-clear reply exact, after which the same break routes through
magnet (ground 0, inventory 1, 9765); mode restore, upgrade clear and
energy reset verified by readback, then magnet J, battery I, phases A-H
and the unmodded control (`items: none`) all green in the same run.
SELFTEST leg **FAIL + EXIT:1** at phase K: `void: 0 cobblestone on the
ground, expected 1`, naming the observed count. Coverage: filter
command/readback rows `tested`; matcher rows `tested` (unit: empty allow,
empty-drops disallow, whitelist and blacklist hit/miss any-drop semantics;
in game: empty-allow inert void, blacklist void, precedence, cleared
re-allow); component-differentiated filters and the cache-miss window are
recorded deviations above; settings and filter **screens** remain
`not ported` (item 3 remainder), as do freezing and light placer (item 5)
and creative battery fill-on-install.

### Changelog for 0.2.5

The gadget now carries a filter list with a whitelist/blacklist mode, set
with `/mininggadgets filter add`, `remove`, `clear`, `list` and
`whitelist`. With Void Junk installed, a break the matcher disallows —
blacklist mode with a matching drop, or whitelist mode with none — voids
its drops and experience entirely, at void's 210 FE per block (235 FE with
the magnet also installed, which the void gate still wins over). With no
filters configured, void stays inert exactly as upstream allows, and
clearing the filters restores the previous routing at once. Proved in
game: empty-allow inert void, blacklist voided break (ground 0, inventory
0, block broken), magnet+void precedence, cleared re-allow through the
magnet, and every earlier phase unchanged. Package: 163 entries, 143444 B,
sha256 58575c605a766078b8841c80de4b801fed12c7c4cc3bce35ec4accadb959a595.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Freezing upgrade effect (gap line: deviations item 5 remainder, "Freezing
… are charged per operation" costs; upstream `Upgrade.FREEZING` with
per-operation config pricing). Gate first whether pin 7ec3f5b can turn a
targeted fluid/block into ice or frosted ice from the laser's break path
(the authorized break's candidate read already distinguishes fluids), and
re-derive its cost rule from `Config` at the gate. Concrete assertion if
expressible: with `freezing` active, firing at a waterlogged or still-water
target in range leaves frosted ice or ice in the aimed cell at the gated
FE price with the buffer delta quoted; the inactive control leaves the
water untouched at 200 FE; `SELFTEST=1` inverts the cell expectation and
must FAIL EXIT:1 naming the observed block.

## Freezing upgrade effect (0.2.6, 2026-12-15)

Deviations item 5 is fixed for freezing: a laser break with freezing
installed converts its fluid neighbours, at 100 FE per converted cell on
top of the break price. Evidence:
`ports/_shared/evidence/mininggadgets/freezing/` (gate log first, including
the two failed in-game attempts that shaped the snapshot design). Upstream
was re-read at tag v1.18.8 `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`
(clone deleted after the gate log).

### Gate cites and cost derivation (brief assumption corrected)

Upstream freezing never makes frosted ice. Identity:
`Upgrade.FREEZING("freezing", Registration.FREEZING, () -> 0)` at
`Upgrade.java:32` ("applied at operation based on config"), item
`upgrade_freezing` at `Registration.java:85`. Cost re-derived:
`UPGRADECOST_FREEZE` default **100** (`Config.java:98-99`, "Cost per block
Frozen") charged **per converted neighbour cell**, not per block broken
(freezing's per-block cost is 0; the port already priced it that way). With
the 200 FE base (`Config.java:68-69`) a freezing break costs 200 plus 100
per converted cell. Mechanics: at break completion
(`RenderBlockTileEntity.setDurability` lines 183-186) `freeze()` scans the
six neighbours of the broken block: still lava → **obsidian**, still water
→ **packed ice**, flowing water or lava → **cobblestone**, each charged
before the write; a waterlogged neighbour merely loses its water
(`replaceBlockWithAlternative` lines 220-246, waterlogged branch first).
Freezing particles on aimed sources (`MiningGadget.java:429-435`) are the
client half, not ported.

### What landed (0.2.6)

- Pure rule `runtime::freeze_outcome` (+ `freezing_active`, `FREEZE_COST`):
  waterlogged → clear water only; still water → packed ice; still lava →
  obsidian; flowing either → cobblestone; anything else → nothing.
- In `fire()`, when freezing is active the six neighbours' outcomes are
  snapshotted **before** each destroy and applied only on a successful
  break: charge `FREEZE_COST` per cell (partial charge allowed, stopping
  at an empty buffer), then `set_block` the outcome state (waterlogged
  flips via `BlockState::with`). Snapshot-before-destroy is the recorded
  engine deviation: this engine ticks fluids synchronously during the
  break's neighbour updates, so a post-break read misses flowing
  neighbours that upstream's tick-scheduled flow still shows (measured in
  game: a placed flowing cell drained before the post-break read, and a
  source did not establish lateral flow within harness waits — the
  flowing→cobblestone outcome is therefore unit-proven only, with source
  conversions proven in game). Upstream's empty-buffer tail (conversions
  continue on negative energy) is corrected: nothing converts for free.
  The charge-before-write order and per-cell price match upstream.

### TDD and ladder

Red first, forwarded (`test-red.log`): 51 passed, 2 failed (freeze outcome
table and freezing-active under stubs; the 50 baseline intact, cost pin
green). Green: **53 passed**. Clippy exit 0 forwarded; fmt `--check` exit
0 forwarded after applying its hunks locally. Package build x2 forwarded
byte-identical (final bytes after the snapshot refactor:
`d1d2c62e…96a6`); `cargo horizon-mod check` exit 0; `fits` `7ec3f5b made
for` exit 0; `verify-sdk-package.py` 1/1 forwarded and fresh local (tests
line 53). Queue at decisions: local slots saturated (5/5, 10-17 waiting),
so every compile step forwarded first. Launcher binary per leg (released
0.2.110 primary, per repin): game build — forwarded released EXIT:7 fresh
twice (once per byte-set, far-side Nightly gap), scoped-local released
EXIT:0 both times (`native-7ec3f5b-cedda736e885` first bytes,
`native-7ec3f5b-c5f210979952` final bytes), **no pin-built override used
anywhere**. E2E legs: forwarded attempts EXIT:1 at the far-side export
build (kept, with disclosed recap on the selftest one); local legs on the
released export. Two in-game failures shaped the final harness and are
kept in the evidence: the first favouring cell read (flowed east/west
neighbours converting correctly under upstream rules, fixed by clearing
those cells in setup) and the flowing-cell drain (fixed by the snapshot
design above for source fluids; flowing itself unit-only per the
deviation). Ground-count legs also hardened after a pickup-reach flake
(fast fire + step-aside reads); assertions unchanged in strength.

### In-game proof (new bytes, phases L then K, J, I, A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0**: inactive control — water and
lava neighbours read `minecraft:water` / `minecraft:lava` untouched at
buffer 9800 (200 exact); freezing install reply exact `Mining Gadget
upgrades: freezing, per block 200, range 1 of 1.`; active break reads
`minecraft:packed_ice` (south) and `minecraft:obsidian` (north) at buffer
**9600** (200 + 100 + 100 exact, quoted in the log). Filters/void K,
magnet J, battery I, phases A-H and the unmodded control all stay green in
the same run. SELFTEST leg **FAIL + EXIT:1** at phase L: `freezing: the
water neighbour is 'minecraft:packed_ice', expected minecraft:water`,
naming the observed block. Coverage: source-water and source-lava
conversions `tested` in game; flowing→cobblestone and waterlogged-clear
`tested` at unit level (engine fluid timing deviation above); per-cell
100 FE pricing `tested` in game (9600) and unit; freezing particles
`not ported` (client half, item 3); light placer remains the item-5
remainder.

### Changelog for 0.2.6

Freezing now works: with the freezing upgrade installed, every block the
laser breaks freezes its fluid neighbours — still water becomes packed
ice, still lava becomes obsidian, flowing water or lava becomes
cobblestone, and a waterlogged block simply loses its water — at 100 FE
per converted cell on top of the usual per-block price. Without the
upgrade, fluids are untouched exactly as before. Proved in game: packed
ice and obsidian neighbours at the exact 400 FE total for the break plus
both conversions, both fluids untouched at 200 FE in the inactive
control, SELFTEST failing on the observed packed-ice cell, and every
earlier phase unchanged. Package: 163 entries, 145592 B, sha256
d1d2c62e6e6b5a264f0072aa4116975a9245b96e8213b3fdae5f5befa4cb96a6.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Light Placer upgrade effect (gap line: deviations item 5 remainder, the
last unported upgrade effect; upstream `Upgrade.LIGHT_PLACER` with
per-operation config pricing at `Config.UPGRADECOST_LIGHT`). Gate first
whether the laser path can place a light block (minerslight) into the
aimed cell from `fire()` at pin 7ec3f5b and re-derive its cost rule from
`Config` at the gate. Concrete assertion if expressible: with `light_placer`
active, firing at the aimed air cell places `mininggadgets:minerslight`
there at the gated FE price (buffer delta quoted in the log); the inactive
control leaves the cell air at 200 FE for the aimed block; `SELFTEST=1`
inverts the cell expectation and must FAIL EXIT:1 naming the observed
block. The minerslight block itself is content item 9 of the deviations
list (blocks not carried), so the gate must also state whether its
registration lands in the same slice or blocks it.

## Light Placer upgrade effect (0.2.7, 2026-12-15)

Deviations item 5 is fully landed and item 9's minerslight part is closed:
with light_placer installed, a shot into dim air places the registered
`mininggadgets:minerslight` block at 100 FE. Evidence:
`ports/_shared/evidence/mininggadgets/lightplacer/` (gate log first).
Upstream was re-read at tag v1.18.8 `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`
(clone deleted after the gate log); minerslight registration was judged
same-surface at the gate and lands in this slice.

### Gate cites and cost derivation

Identity: `Upgrade.LIGHT_PLACER("light_placer", Registration.LIGHT_PLACER,
() -> 0)` at `Upgrade.java:33` ("applied at operation based on config");
item `upgrade_light_placer` at `Registration.java:84`. Cost re-derived:
`UPGRADECOST_LIGHT` default **100** (`Config.java:96-97`, "Cost per Light
Block placed"), charged per placement, never per block (the port already
priced light_placer at 0 per-block). Placement trigger
(`MiningGadget.java:504-521`, after the mining loop each use tick): cell =
aimed block + hit-face direction, shifted right by miningRange/2
(clockwise from player facing on a vertical face, counter-clockwise from
the side otherwise); places only when max local raw brightness there is
`<= 7`, the cell is air, and stored energy is **strictly greater** than
the cost; then drains the cost. MinersLight block
(`common/blocks/MinersLight.java:19-21,25-45`): no collision, strength 0,
lightLevel 14, replaceable, invisible render shape, registered
`minerslight` (`Registration.java:55`) with its BlockItem (`:71`);
`MiningCollect.isValid` excludes it as a laser target (line 98).

### What landed (0.2.7)

- Content: `mininggadgets:minerslight` declared from vanilla's
  `minecraft:light` template (invisible, empty collision — matching the
  upstream INVISIBLE render and no-collision shape) at `level=14` default
  state, hardness/resistance 0, with its block item; blockstate and item
  models point at vanilla's empty `light_14` model. The assemble script
  writes these files (section 7) and now also carries the 0.2.1
  `minecraft:tool` component on gadget declarations, so a rerun
  reproduces the whole tree (verified byte-identical outside the new
  minerslight files and the creative-tab entry). Lang was already carried
  from the jar.
- Pure rules: `runtime::light_cell` (face + right-shift geometry),
  `light_places` (air + brightness ≤ 7 + energy > cost), `LIGHT_COST`,
  `light_placer_active`.
- `fire()`: after the target loop (and on the targets-empty path, as
  upstream places light even when nothing breaks that tick) the light
  cell is read fresh (both brightness layers, air test by block id),
  charged with `spend` before the `set_block` write. One placement per
  shot (slice-1 pulse model; upstream is per-tick — the occupied-cell
  condition stops repeats either way). `candidate()` now reads a
  minerslight as air so the laser never targets its own light, mirroring
  `MiningCollect:98`.

### TDD and ladder

Red first, forwarded (`test-red.log`): 54 passed, 3 failed (light-placer
active, cell geometry, placement conditions under stubs; the 53 baseline
intact). Green: **57 passed** (one `String`/`&str` mismatch in the first
glue draft fixed). Clippy exit 0 forwarded; fmt `--check` exit 0
forwarded. Package build x2 forwarded byte-identical; `cargo horizon-mod
check` exit 0 (167 entries, minerslight declaration included); `fits`
`7ec3f5b made for` exit 0; `verify-sdk-package.py` 1/1 forwarded and fresh
local (tests line 57). Queue at decisions: local slots saturated (5/5,
10-17 waiting), so every compile step forwarded first. Launcher binary
per leg (released 0.2.110 primary, per repin): game build — forwarded
released EXIT:7 fresh (far-side Nightly gap), scoped-local released
attempt 1 EXIT:10 on the shared-instance race (concurrent
disenchanting_table tag took the scan; mininggadgets compiled), retry
EXIT:0 exporting `native-7ec3f5b-e2c3030b7d5b`, **no pin-built override
used anywhere**. E2E legs: forwarded attempts EXIT:1 at the far-side
export build (kept); local legs on the released export.

### In-game proof (new bytes, phases M then L, K, J, I, A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0** in a sealed dark pocket
(brightness 0): inactive shot leaves the light cell `minecraft:air` at
buffer 9800 (200 exact); install reply exact `Mining Gadget upgrades:
light_placer, per block 200, range 1 of 1.`; active shot reads the cell
`mininggadgets:minerslight` at buffer **9700** (200 break + 100 light
exact); a second shot over the occupied cell breaks the stone only
(buffer 9800, no second light charge, cell kept). Freezing L,
filters/void K, magnet J, battery I, phases A-H and the unmodded control
(`items: none`) all stay green in the same run. The aimed stone breaks
normally in every light leg (placement is past its face, not instead of
the break). SELFTEST leg **FAIL + EXIT:1** at phase M: `light placer: the
light cell is 'mininggadgets:minerslight', expected minecraft:air`,
naming the observed block. Coverage: placement geometry and conditions
`tested` (unit tables for every face/range plus the in-game pocket legs);
brightness >7 and energy == cost refusals unit-tested; upstream's
per-tick cadence and light particles remain the client-half/pulse-model
deviations above.

### Changelog for 0.2.7

Light Placer now places light. With the upgrade installed, a shot whose
light cell — just past the aimed face, shifted right by half the mining
range — is air and dim (brightest layer at most 7) lays down the new
`mininggadgets:minerslight` block (light level 14, no collision) for
100 FE, charged before the block is written and only when the buffer
holds strictly more than that. The laser never mines its own light, and
an occupied cell is never charged twice. Proved in game in a dark pocket:
air cell untouched without the upgrade, minerslight placed at the exact
300 FE total with it, no second charge over the occupied cell, SELFTEST
failing on the observed block, and every earlier phase unchanged.
Package: 167 entries, 148039 B, sha256
ad26f3c3a42d6d9247eb0fda53fbc329bc2cc27446895ded8f45aea402cad13f.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Modification Table (gap line: deviations item 4, "No Modification Table";
the last item-3/4 remainder alongside the settings/filter screens). Gate
first what a minimal faithful table needs at pin 7ec3f5b (block entity +
menu/screen registration and the insert/extract semantics of upstream
`ModificationTableCommands.insertButton/extractButton`, already cited in
the battery gate) against the port's harness-command precedent (upgrade
commands write the same component the table would). Concrete assertion if
expressible: placing `mininggadgets:modificationtable` and inserting an
upgrade card through its menu (or the stated fallback) writes the same
`mininggadgets:upgrades` list the `/mininggadgets upgrade` command writes,
read back parsed from `/mininggadgets info`; extracting returns the card
to the player's inventory; `SELFTEST=1` inverts the inventory expectation
and must FAIL EXIT:1. State explicitly whether the full menu/screen is in
scope or the command-backed component is the landed subset.

## Modification Table (command-backed subset, 0.2.8, 2026-12-15)

Scope verdict from the gate: the full menu/screen is **deferred** (surfaces
all present — BE item-handler binding, `MenusRegistrar`/`MenuPart`,
`PlayerRef::open_menu(BlockEntityRef)`, menu_clicked/menu_button/
menu_quick_move hooks — but a machines+client build of its own, and no
faked screen is claimed). Landed instead: the registered table block plus
faithful insert/extract semantics through `/mininggadgets table insert`
and `table extract`, the stated fallback route. Evidence:
`ports/_shared/evidence/mininggadgets/modtable/` (gate log first, including
the two content-crash iterations). Upstream was re-read at tag v1.18.8
`37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481` (clone deleted after the gate log).

### Gate cites

Block/BE/container: `ModificationTable.java:30-70` (HorizontalDirectional,
strength 2.0, EntityBlock, useWithoutItem opens BE menu, onRemove drops
contents); BE handler 2 slots with slot 0 gadget-only
(`ModificationTableTileEntity.java:23`, `ModificationTableHandler.java:17-20`);
container exposes slot 0 + player inventory
(`ModificationTableContainer.java:57-62`), shift-clicking a card calls
`insertButton` and shrinks it (`:127-136`); screen insert/extract go
through `PacketInsertUpgrade`/`PacketExtractUpgrade` to the same commands.
Insert semantics (`ModificationTableCommands.java:19-73`, battery-gate
cites stand): empty/duplicate refused, range/size side-effects (derived
in the port from the list), silk/fortune mutual-disable of the **new**
card (`:51-52`), battery capacity/tier writes (derived; creative fill
remains its own gap). Extract (`:75-114`): exact-name removal, card back
to inventory or dropped, derived resets. Upgrades component:
`upgrade_data` list of {name, active} — the port's existing list form.

### What landed (0.2.8)

- Block: `mininggadgets:modificationtable` declared from the lever
  template (facing placement behaviour, no BE), full-cube shapes per
  facing, hardness 2.0 / resistance 6.0 (upstream strength(2.0f)), jar
  blockstate/model/textures carried by the assemble script (section 4b/8)
  with a generated 24-variant blockstate covering every lever tuple
  (the jar's facing-only variants refuse the content root — met in game,
  fixed), loot table dropping its own item, recipe carried.
- Pure rules: `runtime::apply_insert` (append active; duplicate by base
  name and unknown refused; silk/fortune presence disables the **new**
  card) and `apply_extract` (exact-name removal). The existing
  `/mininggadgets upgrade` command now shares `apply_insert`, so the
  silk/fortune rule applies there too (alignment fix, recorded).
- Commands: `table insert <name>` consumes one `upgrade_<name>` card from
  the player's inventory (any slot) and installs it on the held gadget;
  `table extract <name>` removes it and gives the card back via
  `give_stack` (overflow thrown, as upstream's add-or-drop). Replies and
  refusals are exact-pinned in game. No menu, no screen: using the block
  does nothing in this subset (lever template toggles its powered state —
  cosmetic deviation), and no GUI is claimed anywhere.

### TDD and ladder

Red first, forwarded (`test-red.log`): 57 passed, 4 failed (insert append,
duplicate/unknown, silk/fortune both directions + presence-based,
exact-name extract under stubs). Green: **61 passed**. Clippy exit 0
forwarded (one unused-Result fix in the card consume); fmt `--check`
exit 0 forwarded. Package build x2 forwarded byte-identical per byte-set
(three sets across the blockstate fixes; final: 155419 B
`9b7998ea…e64`); `cargo horizon-mod check` exit 0 (179 entries); `fits`
`7ec3f5b made for` exit 0; `verify-sdk-package.py` 1/1 forwarded and fresh
local (tests line 61). Queue at decisions: local slots saturated (5/5,
10-17 waiting), so every compile step forwarded first. Placement
correction honoured mid-slice (orchestrator): after the local build
waiter was terminated, remaining legs were re-issued **forwarded** —
forwarded released build compiled the mod far-side (twice stopped only by
the shared-instance built-tag race with concurrent
disenchanting_table/xnet builds, both logged), and forwarded e2e legs ran
in game far-side until the loot-leg assert exposed a stale ensure-export
cache (manifest unchanged by the loot fix); local legs then ran on final
bytes after fresh forwarded failures of the exact legs, as licensed.
Launcher binary per leg (released 0.2.110 primary, per repin): game
build — forwarded released EXIT:10 on the SDK-channel gap at first
attempt (before the sync_pins convergence), then forwarded compile
successes stopped by the tag race; local released build EXIT:0 for the
acceptance legs (`native-7ec3f5b-a4a5f02d50e7`, final bytes), **no
pin-built override used anywhere**. E2E legs: forwarded attempts ran
in game far-side (PASS-leg asserts green through the silk/fortune leg
before the stale-cache loot assert; SELFTEST forwarded FAIL exact at the
extract count); local legs on final bytes. Tier G skipped (brief lists
GitHub read-only; leased/forwarded legs are the acceptance path).

### In-game proof (new bytes, phases N then M, L, K, J, I, A-H in one run)

Default leg `e2e-pass.log` **PASS + EXIT:0**: placed block reads
`mininggadgets:modificationtable` exact; table insert reply exact
`Modification Table: installed magnet from your inventory.` with the card
consumed (inventory count 1 → 0) and info line reading per-block 225 with
`upgrades magnet,`; table extract reply exact `Modification Table:
extracted magnet to your inventory.` with the card back (count 1) and
`upgrades empty`; the plain upgrade command writes the same list
(readback `upgrades magnet,`), and a second table extract returns a
second card (count 2); silk/fortune leg reads per-block 230 with
`upgrades fortune_1, silk (off)` (new silk card disabled, fortune stays
on — upstream's rule, quoted from the real info line); breaking the table
leaves the cell `minecraft:air` and exactly one
`mininggadgets:modificationtable` on the ground at 200 FE. Light placer
M, freezing L, filters/void K, magnet J, battery I, phases A-H and the
unmodded control (`items: none`) all stay green in the same run.
SELFTEST leg **FAIL + EXIT:1** at phase N: `table extract: 1
upgrade_magnet in the inventory, expected 0`, naming the observed count.
No screenshot: no GUI is claimed or rendered by this subset (stated per
the vision ruling — the claim is command/component behaviour only).
Coverage: block place/loot `tested`; insert/extract component writes
`tested` (incl. cross-route equivalence with the upgrade command);
silk/fortune rule `tested` (unit + in game); menu/screen, BE slot
persistence and screen buttons `not ported` (next slice below, surfaces
mapped in the gate log).

### Changelog for 0.2.8

The Modification Table block now exists in the world, and its insert and
extract actions are real: `/mininggadgets table insert <name>` consumes
the upgrade card from your inventory and installs it on the held gadget
under the table's own rules (duplicates refused, silk and fortune switch
each other off, battery and size effects derived from the installed
list), and `table extract <name>` removes it again and hands the card
back. The plain `/mininggadgets upgrade` command now applies the same
insert rules. Breaking the table drops the table item itself. Proved in
game: placed block reads exact, magnet card consumed and returned at
exact counts with the info line reading the same list either route
writes, silk inserted over fortune reads back switched off at 230 FE,
the table's own loot drops, SELFTEST failing on the observed card
count, and every earlier phase unchanged. The table's menu and screen
are the next slice (command-backed subset for now, stated plainly).
Package: 179 entries, 155419 B, sha256
9b7998eaca8982c596711b8dd247c482fbaf0c978614d57a3943ea9e5a172e64.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Modification Table menu/screen (the deferred half of this slice; gate log
maps the surfaces: BE item-handler slot 0, `MenusRegistrar`/`MenuPart`,
`PlayerRef::open_menu(BlockEntityRef)`, menu_clicked/menu_button/
menu_quick_move hooks, screen part for drawing). Land the BE + menu +
screen so insert (shift-click card) and extract (screen button) run
through the same pure `apply_insert`/`apply_extract` rules this slice
proved via commands, driven in game through the offscreen menu path
(`ctl menu`/`click-slot`/`click-button`) with a screenshot read-opened in
the same run per the vision ruling. Concrete assertions: open the table
menu on the placed block (parsed `ctl menu` slots show the gadget),
shift-click the magnet card (card consumed, info list gains magnet),
click extract for magnet (card back in inventory at the exact slot
count); `SELFTEST=1` inverts the inventory expectation and must FAIL
EXIT:1. If offscreen menu driving proves impossible at this pin, close
that leg blocked with the exact symbol from the probe and keep the
command-backed subset as the landed scope.

## Modification Table menu (0.2.9, 2026-12-15)

The table now works as a table: placing it and right-clicking opens its
container menu, the gadget sits in slot 0, and shift-clicking an upgrade
card installs it. Extract is take the gadget out, then the proven
`/mininggadgets table extract` command (the 0.2.8 command route). The
custom screen extract button is deferred to the next slice (below).
Evidence: `ports/_shared/evidence/mininggadgets/modtablemenu/` (gate log
first, probe quoted, all ten hosted run logs kept) and the mirrored
default/selftest logs in `ports/_shared/evidence/mininggadgets-e2e/`.
Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted pipeline on branch
`test/github-actions-mininggadgets` in the author repo (final head
`a26157a`); final acceptance run **49557196968** (ladder + e2e jobs
success, default PASS EXIT:0, SELFTEST FAIL EXIT:1, screenshot in the
same default run, read-opened).

### Gate and probe (before menu code)

Upstream cites stand from the modtable gate (container slot 0 + player
inventory at `ModificationTableContainer.java:57-62`, shift-click card
calls `insertButton` and shrinks at `:127-136`, screen extract through
`PacketExtractUpgrade` to `extractButton`). The offscreen probe on the
0.2.8 package quoted the baseline: block placed, empty-hand use toggled
the lever template (`powered=true`), `ctl screen` and `ctl menu`
answered with no menu. Scope verdict recorded in the gate log: BE +
generic container menu + quick-move insert land here; extract button
deferred.

### What landed (0.2.9)

- Block entity and container: `mininggadgets:modificationtable` now
  declares from the barrel template (BE template class; facing and open
  states, generated 8-variant blockstate) with a one-slot `ModContainer`
  (every face reaches slot 0, menu attached). The 0.2.8 lever template's
  powered toggle is gone with the switch; upstream's table has no toggle
  either.
- Menu type: content declaration `data/mininggadgets/horizon/menu/modificationtable.json`
  (`slots: 1`, written by the assemble script). Measured necessity: the
  engine keeps a container's menu only when a registered menu type's
  slot count matches, so without this file the table opened nothing
  (hosted runs 49532495977 through 49545121019).
- Click part: `TableClickPart` registered for the block; both use
  routes return `None` so the engine falls through to opening the
  container menu (the disenchanting_table pattern).
- Slot rules: `MenuPart::menu_slot_rules` — slot 0 takes gadgets only
  (upstream `ModificationTableHandler.isItemValid` for slot 0).
- Shift-click insert: `BlockEntityPart::menu_quick_move` reads the
  gadget from `entity.items[0]`, runs the same pure `apply_insert` as
  the commands (duplicates refused, silk/fortune rule, range/size
  side-effects derived), writes the upgraded stack back and consumes
  one card off the clicked stack. Consuming a one-card stack needs the
  air-stack placeholder: `set_count(0)` is refused because the count is
  nonzero by construction (measured, run 49549304428).
- Extract: take the gadget out of slot 0 (click-slot), then
  `/mininggadgets table extract <name>` (0.2.8 route, `apply_extract`).
  The screen extract button (`menu_button`) is the deferred remainder.
- Screen: procedural one-slot layout (176x166 panel, centred slot;
  `screen()` part). No jar GUI texture is drawn and no button widgets
  exist yet — stated deviation, same class as the engine-panel gap
  other ports record.

### TDD and ladder

Red first (forwarded, `test-red.log`): 61 passed, 2 failed — the new
menu rules (`menu_slot_accepts`: slot 0 gadget-only, other slots/menus
unruled; `quick_move_insert`: player-side card names its upgrade,
container slot and non-cards refused) under stubs, the 61 baseline
command legs intact. Green: **63 passed**. Hosted ladder green on the
final run (fmt, test 63 passed, clippy -D warnings); local bare-cargo
legs recorded as deviations forced by the mid-slice build-slot removal
(owner ruling 2026-12-15): test 63 passed, clippy exit 0, fmt check
exit 0, package build x2 byte-identical, `cargo horizon-mod check`
exit 0, `fits` full-hash `7ec3f5b made for` exit 0,
`verify-sdk-package.py` 1/1 (tests line in its log reads the older
repin log; the hosted unit log carries the 63). Package: 181 entries,
162313 B, sha256
`40ddbae462065aafebbaa00954fe85893d1fca40847e282c37996a803566375d`.

Hosted run history (all kept in the evidence tree; each failure named
its root cause and the next run proved the fix): 49531345824 launch
EXIT:3 (bare `block_key` path resolved to the vanilla block; fixed to
the namespaced id); 49532495977 menu never opened (held gadget claimed
the click in `right_click_block`); 49533191381 player fell into the
void from the stand-near spot past the arena floor (`screen=dead`);
49542074775 still `playing` (no registered block click part);
49543522644 still `playing` (no content menu type declaration);
49545121019 diagnostics run (all click variants reached the block,
nothing opened); 49547393486 menu opened and gadget placed, shift-click
form wrong (`false true` positionals); 49549304428 shift-click correct
form, card refused by the `set_count(0)` guard; 49553427300 card
consumed, harness then selected the gadget while it sat in the table;
49555293355 phase T green in full, phase N loot leg fired the laser at
a block entity (refused, correctly); **49557196968 success** with the
loot leg on vanilla's destroy path. One dispatch inside the run-8
sequence hit the GitHub API hourly quota and was redispatched after
backoff (403 recorded, never a run failure); `gh run watch` polling
early in the slice exhausted quota once — sparse single checks after.

### In-game proof (new bytes, phases T then N, M, L, K, J, I, A-H in one run)

Default leg (run 49557196968) **PASS + EXIT:0**: interact reply
`screen: container`; menu slot count parsed exact (1 container slot);
gadget placed reads `table slot 300: mininggadgets:mininggadget`;
shift-click reply quoted, then card count parsed 0 (consumed) with
slot 300 still the gadget; info after take-out reads `per block 225,
range 1 of 1, upgrades magnet,` at 10000 FE; extract reply exact
`Modification Table: extracted magnet to your inventory.` with card
count 1 and `upgrades empty`. Screenshot in the same run after the
insert assertions, read-opened: a plain panel titled Modification
Table with the gadget icon in its single centred slot, the inventory
grid below holding only the stone (no magnet card — the consumed
state), agreeing with the parsed asserts. Phase N re-proves the
command route on the new bytes (insert/extract exact, cross-route
equivalence, silk-off at 230) and the loot leg on the destroy path
(cell `minecraft:air`, ground modificationtable 1, buffer untouched
at 10000 — the laser correctly refuses the BE table). Phases M, L, K,
J, I, A-H and the unmodded control all stay green. SELFTEST leg
**FAIL + EXIT:1** at phase T: `menu extract: 1 upgrade_magnet in the
inventory, expected 0`, naming the observed count. Coverage: menu
open/slot readback `tested`; slot-0 placement `tested` (non-gadget
refusal is unit-tested via `menu_slot_accepts`; a click-slot attempt
with a non-gadget was not driven in game); shift-click insert +
consume `tested` (partial-stack remainder unit-shaped code path only —
the in-game leg uses a one-card stack); extract via take-out + command
`tested`; screen extract button `not ported` (next slice); BE contents
dropping on break not separately asserted (loot leg breaks an empty
table).

### Changelog for 0.2.9

The Modification Table is now a working machine interface. Right-click
it to open its menu, put a Mining Gadget in the slot, and shift-click
an upgrade card from your inventory to install it — the card is
consumed, duplicates are refused, silk and fortune still switch each
other off, and battery and range effects follow the installed list,
exactly as the table commands behaved. Take the gadget back out and
`/mininggadgets table extract` returns the card. The table block moved
to a block-entity template (facing/open states), so the old lever-style
toggle is gone. Proved in game: menu opens with one slot, the gadget
reads back in slot 0, the magnet card is consumed and the info line
gains magnet at 225 FE, extract returns the card at the exact count,
a screenshot of the open menu agrees with the parsed reads, SELFTEST
fails on the observed card count, and every earlier phase unchanged.
Package: 181 entries, 162313 B, sha256
40ddbae462065aafebbaa00954fe85893d1fca40847e282c37996a803566375d.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Modification Table screen extract button (the deferred half above;
deviation item 4 remainder). Gate first the screen-button surface at
the current pin (`Screen` button widgets on the `screen()` part and
the `menu_button` hook, against the `entity.items` gadget and the
acting player), then land an Extract button that runs the same pure
`apply_extract` on the gadget in slot 0 and gives the card to the
inventory (overflow thrown, as the command route). Fits the
machines+client tier this slice opened. Concrete assertion: with a
magnet-installed gadget in slot 0 and the menu open, clicking the
screen's extract control returns the card to the inventory at the
exact count and the gadget's info line reads `upgrades empty` after
take-out, with no command sent; `SELFTEST=1` inverts the inventory
expectation and must FAIL EXIT:1 naming the observed count.

## Modification Table screen extract button (0.2.10, 2026-12-15)

The table screen gained its Extract button: with a gadget in slot 0,
pressing the button removes its most recently installed upgrade and
hands the card back, through the same pure `apply_extract` the command
route proved. Evidence: `ports/_shared/evidence/mininggadgets/mgextract/`
(gate log first, upstream clone deleted after it) and the mirrored
hosted logs in `ports/_shared/evidence/mininggadgets-e2e/`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted via `gh-slice.sh`
(prepare from author main at lease base `a26157a`, branch
`test/github-actions-mininggadgets` at `faec24f9`; dispatch, watch-bg +
await, mirror refused the PNG by design so logs and shots were
downloaded with the manual `gh run download` fallback): acceptance run
**49561636265** success on the first dispatch.

### Gate cites

Upstream: the screen's scrolling panel draws installed upgrade card
icons and a click on one sends `ExtractUpgradePayload(tePos, name)`
(`ModificationTableScreen.java:145-174`); the server handler resolves
the table container and calls `extractButton`
(`PacketExtractUpgrade.java:21-30`), which removes the exact-named
upgrade and gives its card to the inventory or drops it
(`ModificationTableCommands.java:77-112`). Landed composition cited:
BE/menu/click-part/slot-rules/quick-move from 0.2.9, `apply_extract`
exact-name rule, take-out + command route. Pin surfaces at 7ec3f5b:
`BlockEntityPart::screen_draw` (drawn controls), `screen_click`
(client point to menu button id), `menu_button` (server, BE out of
world) — the ironfurnaces/hostilenetworks pattern in-tree; driving via
`ctl click-at` at panel origin (from `ctl ui` gui_size) plus button
centre, parsed readbacks (inventory count, slot 300, info line).

### What landed (0.2.10)

- Pure rules: `EXTRACT_BUTTON_RECT` (68,54,40,12 under the gadget slot),
  `extract_button_at` (point to button id 0), `extract_button_center`
  (88,60), `extract_target` (most recently installed entry, exact name
  kept even when switched off; None when empty).
- Glue (`src/table.rs` `TablePart`): `screen_draw` paints the button
  (procedural fills/text, 0 jar-derived bytes), `screen_click` maps the
  press point to the id, `menu_button` runs the extract on the slot-0
  gadget — refuse silently on empty slot, non-gadget, foreign button id
  or nothing installed — writes the upgraded-down gadget back with the
  derived range clamp, and gives the card with `give_stack` (overflow
  thrown at the feet, the command route's recorded behaviour).
- Deviation: upstream clicks a named card icon to choose which upgrade
  leaves; this screen has the one button and removes the most recent.
  With one upgrade installed (the proven leg) the two agree.

### TDD and ladder

Red first (stub rules): 63 passed, 2 failed (`test-red.log` — button
square mapping incl. slot/labelrow misses and centre; extract target
incl. most-recent and inactive-name edges), baseline incl. menu insert
intact. Green: **65 passed**. Hosted ladder green (fmt, test 65,
clippy); local bare-cargo legs as recorded deviations (slot removal):
test 65, clippy/fmt exit 0, build x2 byte-identical, check/fits/
verify-sdk-package exit 0 (verify's tests line reads the older repin
log; hosted unit log carries the 65). Registry main re-read at bump
time (GitLab API): only 0.2.1 present, 0.2.10 unused. Package: 181
entries, 164746 B, sha256
`34a76319d53cec46e35f0718a18163b8dba0137afca3a0b0fc907111925ef44f`.

### In-game proof (new bytes, phases T then N, M, L, K, J, I, A-H in one run)

Default leg (run 49561636265) **PASS + EXIT:0**: menu open parsed (1
container slot), gadget placed reads slot 300 exact, shift-click
consumes the magnet card (count 0); screenshot in the same run (below);
extract button press quoted `extract button click-at 213,97:
{"ok":true,"screen":"container"}`; after the press card count parsed
**1** and slot 300 still `mininggadgets:mininggadget`; take-out then
info reads `per block 200, range 1 of 1, upgrades empty` at 10000 FE
(extract side-effect: price back to base). Command-route equivalence:
phase N proves insert/extract through `table insert`/`extract` on the
same bytes and list in the same run — both routes run the one pure
`apply_extract`. Phases N, M, L, K, J, I, A-H and the unmodded control
all stay green. SELFTEST leg **FAIL + EXIT:1** at phase T:
`button extract: 1 upgrade_magnet in the inventory, expected 0`,
naming the observed count.
Screenshot (run 49561636265, template e2e-shots export, sha256
`b0ed2ecea98c00f716f639e165be9947aaf52a4618367293f9081cb4e65292cd`):
read-opened — Modification Table panel, gadget icon in the centred
slot, a dark Extract button directly below it with its label, inventory
grid below holding only the stone (card consumed at capture time, taken
after insert and before the press). Agrees with the parsed asserts.
Per the screenshot protocol the PNG was then deleted locally (hash
recorded here); it is not committed anywhere.
Coverage: button draw/click mapping `tested` (unit + in-game press);
button extract remove/give/stays-in-slot `tested`; empty-slot,
non-gadget and foreign-id refusals server-side by construction (unit
target edges; not driven in game); per-card selection `not ported`
(deviation above).

### Changelog for 0.2.10

The Modification Table screen now extracts too. Its Extract button,
under the gadget slot, removes the most recently installed upgrade
from the gadget in the table and hands you the card — the same exact
removal the table extract command performs, with the gadget staying in
the slot and its price and range following the shortened list. Proved
in game on the hosted pipeline: menu opens with the gadget in slot 0,
shift-click installs the magnet card, the button press returns it at
the exact count with the gadget still in the slot and the info line
reading upgrades empty at the base price, a screenshot of the open
menu shows the button under the gadget, SELFTEST fails on the observed
card count, and every earlier phase unchanged. Package: 181 entries,
164746 B, sha256
34a76319d53cec46e35f0718a18163b8dba0137afca3a0b0fc907111925ef44f.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Settings/filter screens (deviation item 3 remainder: the gadget's
settings screen and filter screen against the ghost filter inventory
this port carries as component + harness commands since 0.2.5). Gate
first the screen surfaces for a multi-slot ghost-inventory editor at
the current pin (screen slots beyond the container's, slot pickup
rules for ghost stacks against `ItemStack.matches` component equality,
and an offscreen click drive), then land the filter screen bound to the
existing `mininggadgets:filters` component so adding/removing filters
by click writes the same list the filter commands write. Fits the
machines+client tier. Concrete assertion: blacklist `minecraft:cobblestone`
through the screen (parsed slot readback exact), toggle to blacklist,
fire at stone with void installed leaving ground 0 and inventory 0 at
210 FE; clearing through the screen restores normal drops;
`SELFTEST=1` inverts the ground expectation and must FAIL EXIT:1
naming the observed count. Hosted pipeline per the standing GH-primary
procedure.

## Filter screen on the modification table (0.2.11, 2026-12-15)

The table screen is now also the filter editor: thirty ghost slots
bound to the gadget in slot 0, a mode toggle and a clear button, all
writing the same `mininggadgets:filters` component the filter commands
write. Evidence: `ports/_shared/evidence/mininggadgets/filterscreens/`
(gate log first; five hosted runs kept) and mirrored logs in
`ports/_shared/evidence/mininggadgets-e2e/`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted via `gh-slice.sh`
(balance routing decided GitHub for the full kind on every dispatch;
branch head `18412c94`, lease base chain from `a26157a`): acceptance
run **49570907341** success (ladder + e2e + inverted selftest, route
decision and logs mirrored, screenshots read-opened then deleted).

### Gate cites and binding verdict

Upstream: settings screen Edit Filters button opens the filter
container (`MiningSettingScreen.java:91-93`); ghost clicks copy the
carried stack split to 1 into the slot and packet it to the handler
wrapping the live gadget stack (`FilterScreen.java:51-61`,
`PacketGhostSlot.java:21-27`, `DataComponentHandler.java:12-60`);
whitelist toggle packet flips the component
(`PacketToggleFilters.java`, `MiningSettingScreen.java:97-100`);
ghosts refuse pickup and gadget placement (`GhostSlot.java:17-38`).
Binding at this pin (measured, runs below): the table container grows
1 to 31 slots (gadget + 30 ghosts in the BE items payload, menu type
31, taller 176x222 screen). A block-entity tick keeps ghosts and the
slot-0 gadget's component equal in both directions (fill ghosts from
the component when a gadget arrives; thereafter the component follows
the ghosts; slot empty clears the ghosts). Deviations: real BE slots
instead of copy-ghosts (placing consumes the placed item; after the
slot-0 gadget leaves, cleared ghosts' items are gone, where upstream's
copy never left the hand); pickup refusal dropped — measured at this
pin, the refusal is consulted while planning the placement click
itself and the ghost never fills (runs 49565541523/49566725696) — so
taking a ghost back out clears it through the same tick sync;
clearing runs through the Clear button instead of upstream's
empty-carried ghost click (no BE-scoped click hook exists at this
pin); sync lags edits by under a tick instead of per click; no
separate settings screen (its upgrade/size/range controls remain
item 3's remainder).

### What landed (0.2.11)

- Pure rules: `TABLE_SLOTS`/`GHOST_SLOTS`/`GHOST_MAX_STACK`,
  `TOGGLE_BUTTON_ID`/`CLEAR_BUTTON_ID` rects, `table_button_at`
  (three-button row), `menu_slot_accepts` ghost arm (non-gadgets only),
  `ghost_filter_ids` (ordered, deduped) and
  `ghost_slots_from_filters` (first 30, padded).
- Glue: container 31 slots (automation still reaches only slot 0),
  screen layout (ghost grid 9x3+3, gadget slot, Clear/Extract/Mode
  row), button draw/click for the row, `menu_button` arms for toggle
  (whitelist flip on the slot-0 gadget) and clear (ghosts emptied +
  component emptied), slot rules for ghosts (max stack 1), and the
  tick sync — which also resolves written filter ids into the session
  key cache the break-time matcher reads (a screen-written filter the
  command path never resolved dropped instead of voiding; run
  49569688237 named it, fixed and re-proven).

### TDD and ladder

Red first (stubs): 64 passed, 3 failed (`test-red.log` — ghost slot
acceptance, three-button mapping, ghost/list spelling), 65 baseline
incl. extract-button legs intact at entry (67 total with the two new
tests). Green: **67 passed**. Hosted ladder green (fmt, test 67,
clippy); local bare-cargo legs as recorded deviations (slot removal):
test 67, clippy/fmt exit 0, build x2 byte-identical, check/fits/
verify-sdk-package exit 0 (verify's tests line reads the older repin
log; hosted unit log carries the 67). Registry main re-read at bump:
only 0.2.1, 0.2.11 unused. Package: 181 entries, 168109 B, sha256
`a73db521c39824895514692e6e6c486e0df6c369047fdb29df2630fe5b7907c3`.
Hosted run history (all kept): 49565541523 ghost placement refused
(pickup refusal consulted on placement; run 49566725696 with carried
readbacks proved the ghost vanished within 2 ticks — refusal removed,
occupied-ghost guard added), 49568558705 harness selected stone before
its give (phase order), 49569688237 component exact but void dropped
(key-cache resolution missing on the screen path), **49570907341
success**.

### In-game proof (new bytes, phases U then T, N, M, L, K, J, I, A-H in one run)

Default leg (run 49570907341) **PASS + EXIT:0**: menu shows 31
container slots; gadget placed reads slot 300 exact; ghost slot 301
reads `minecraft:cobblestone` after placement; mode button press
quoted; component readback exact `Mining Gadget filters:
minecraft:cobblestone, mode blacklist.`; void break ground **0**,
inventory **0**, block air at **210 FE** (buffer 9790); Clear button
press, ghost reads empty, component readback `filters: empty, mode
blacklist.`; post-clear break drops ground **1** at 210 FE. Entry
state restored for phase K (`empty, mode whitelist` readback quoted
in K itself). T extract-button, N command table legs and every
earlier phase stay green in the same run. SELFTEST leg **FAIL +
EXIT:1** at phase U: `screen void: 0 cobblestone on the ground,
expected 1`, naming the observed count.
Screenshots in the same run, read-opened: `filterscreen.png`
(sha256 `fe4847f6530ee142b8d21b35360aeabc2f0c0531e173fdfab38d665a38daf6f3`)
shows the ghost grid with cobblestone in its first slot, the gadget
centred below, Clear/Extract/Mode buttons and the stone in the
hotbar; `modtablemenu.png` (sha256
`5df5fa199d864dea54f0a50e1b98a9bf63643e0f8de7c5015782163bd00eef02`)
shows the emptied grid after the clear leg with the same buttons.
Both agree with the parsed asserts. Per protocol both PNGs were
deleted locally after analysis (hashes recorded here and in the
mirror manifest); neither is committed anywhere.
Coverage: ghost place/readback `tested`; mode toggle + component
readback `tested`; screen-set void `tested` (incl. the key-cache
resolution the screen path needs); screen clear + restored drops
`tested`; ghost duplicate/overflow (31st filter) unit-shaped via
`ghost_slots_from_filters` truncation, not driven in game; settings
screen controls `not ported` (item 3 remainder).

### Changelog for 0.2.11

The Modification Table screen now edits the gadget's filters. Its
thirty ghost slots sit above the gadget slot: put an item in one and
the gadget's filter list carries it (the list travels with the gadget
when you take it out), the Mode button flips between whitelist and
blacklist, and Clear empties the list — the same component the
filter commands write, read back exact. With Void Junk installed, a
screen-blacklisted cobblestone now voids its break (nothing on the
ground, nothing in your inventory, 210 FE), and clearing the screen
lets the drops fall again. Proved in game on the hosted pipeline:
ghost slot reads back the cobblestone, the component reads
blacklist cobblestone, the voided break leaves the ground empty at
210 FE, the clear restores the drop, screenshots of both screen
states agree with the parsed reads, SELFTEST fails on the observed
ground count, and every earlier phase unchanged. Package: 181
entries, 168109 B, sha256
a73db521c39824895514692e6e6c486e0df6c369047fdb29df2630fe5b7907c3.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Settings screen controls (deviation item 3 remainder: `MiningSettingScreen`
upgrade toggles, size and range buttons). Gate first the client item
screen route at this pin (opening a gadget-bound screen from the item
use path without claiming the laser click, and which of its controls
bind to components this port already carries: upgrades list, range,
filters whitelist), then land the settings controls that map to
existing pure rules (upgrade toggle through `apply_insert`/
`apply_extract`, range through the existing range clamp) behind the
same component readbacks the commands already prove. Fits the
machines+client tier. Concrete assertion: toggling size_1 on through
the settings screen reads back in the info line (range capacity and
price exact) with no command sent, and a shot mines the 3x3 face at
the exact FE; `SELFTEST=1` inverts the buffer expectation and must
FAIL EXIT:1 naming the observed buffer. Hosted pipeline per the
standing GH-primary procedure.

## Settings controls on the modification table (0.2.12, 2026-12-15)

The table screen gained the settings controls that bind to state this
port carries: a Size button cycling the mining range, and toggle
squares for the nine toggleable upgrades flipping their active flags.
Evidence: `ports/_shared/evidence/mininggadgets/settings/` (gate log
first, five hosted runs kept) and mirrored logs in
`ports/_shared/evidence/mininggadgets-e2e/`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted via `gh-slice.sh`
(balance routing decided GitHub for the full kind on every dispatch,
`ROUTE_DECISION backend=github kind=full` quoted in the mirror
evidence; branch head `eb215a7b`): acceptance run **49581275246**
success.

### Gate cites and binding verdict

Upstream: the settings screen opens from the held gadget (sneak-use or
its keybind, `MiningGadget.java:230-238`, `ClientEvents.java:62-71`);
its Size button cycles range +2 wrapping at the installed maximum and
packets `ChangeMiningSizePayload` (`MiningSettingScreen.java:108-118`,
`MiningGadget.java:163-175`); one ToggleButton per installed
toggleable upgrade packets `UpdateUpgradePayload`, whose server flip
also switches fortune/silk off against each other
(`MiningSettingScreen.java:74-83`, `UpgradeTools.java:41-59`). At this
pin there is no item-scoped screen part: `screen_click`/`menu_button`/
`screen_draw` are block-entity-scoped and `MenuPart` carries no click
hook, so a standalone held-item settings screen cannot map presses —
that form is `blocked` on that scope, and the controls bind to the
table screen instead (the proven BE button route), stated deviation.
Not bound (no port components): beam-range slider, size-mode cycle,
visuals menu, precision toggle, volume and freeze-delay sliders.

### What landed (0.2.12)

- Pure rules: `next_mining_range` (wrap at max, +2 below, max 1 stays
  1), `toggle_upgrade` (exact-name flip plus upstream's silk/fortune
  side-disable, applied whether or not the pressed upgrade is
  installed), `upgrade_toggle_state` (0 absent / 1 inactive / 2
  active), Size button rect/id and toggle-square rects/ids;
  `table_button_at` now covers the button row, Size button and the
  nine squares.
- Glue: taller screen (176x278) with the toggle-square row shaded
  from BE data slots (tick sync maintains states beside the ghost
  flag), Size button writing the cycled range on the slot-0 gadget,
  square presses flipping active flags with the derived range clamp.
  No command surface changed; info remains the readback.

### TDD and ladder

Red first (stubs): 66 passed, 3 failed (`test-red.log` — size cycle,
toggle flip/side-disable/state, button mapping incl. squares).
Green: **69 passed**. Hosted ladder green (fmt, test 69, clippy);
local bare-cargo legs as recorded deviations: test 69, clippy/fmt
exit 0, build x2 byte-identical, check/fits/verify exit 0. Registry
main re-read at bump: only 0.2.1, 0.2.12 unused. Package: 181
entries, 170065 B, sha256
`5a14b5aeae42acb0ff8abc60f88de62a94a4c0a4e238601fd48da268a0c4e5fc`.
Hosted history (all kept): 49575470744/49576720200/49579539537 phase L
inactive lava turned natural obsidian (engine synchronous fluid
settling race — sealed pocket, fast read, then the inactive assert
moved to the water source + charge, the port-only proof; lava cell
echoed), 49578157461 L's west seal blocked phase B's aim (unsealed at
L's end), **49581275246 success**.

### In-game proof (new bytes, phases V then U, T, N, M, L, K, J, I, A-H in one run)

Default leg (run 49581275246) **PASS + EXIT:0**: size_1 installed by
shift-click (consumed), Size button press quoted
(`click-at ... {"ok":true,"screen":"container"}`), info readback
exact `range 3 of 3, upgrades size_1,` at 10000 FE with no range or
upgrade command sent in the leg; 3x3 shot `9 air, 9 cobblestone,
buffer asserted 8200` (1800 FE exact); wrap press reads `range 1 of
3`; fortune_1 square press reads `upgrades size_1, fortune_1 (off)`
at per-block 200. U/T/N/M/L/K/J/I/A-H and the control stay green in
the same run (L inactive now asserts the water source + charge; its
lava neighbour is echoed, per the race above). SELFTEST leg
**FAIL + EXIT:1** at phase V: `the buffer is 8200 FE, expected 8100`,
naming the observed buffer.
Screenshots in the same run, read-opened then deleted per protocol:
`settings.png` (sha256
`dc61002ddd8a98d52b6dcdf0babf8c0c571006916da1846b72a1fc486b40020a`)
shows the toggle-square row under the gadget slot, Clear/Extract/Mode
buttons and the Size button; `filterscreen.png` (sha256
`5ed61a042847bfba268ae39d25695587e5128ebefe800c7d8bc2aa8182f77ea9`)
shows the cobble ghost with the same controls; `modtablemenu.png`
(sha256 `bc4be8f3aebea791b353b8715c65a6a684001abe4db12d5c2cf6f88b477ecbfd`)
shows the cleared grid. All agree with the parsed asserts.
Coverage: Size cycle incl. wrap `tested` (unit ladder + in game);
toggle flip on/off directions `tested` (off in game, on by the same
rule inverted — unit both ways); silk/fortune side-disable `tested`
(unit; in game the off readback); toggle states shading `tested`
(unit + screenshots); standalone settings screen `blocked` (gate);
size-mode/visuals/precision/volume/freeze-delay `not ported` (no
components).

### Changelog for 0.2.12

The table screen now carries the gadget's settings controls. The Size
button cycles the mining range through the sizes your installed size
upgrades allow (1 to 3 to 5, wrapping back to 1), and the toggle
squares switch the toggleable upgrades — silk, fortune and efficiency
— on and off where they sit installed, fortune and silk switching
each other off as upstream does. Proved in game on the hosted
pipeline: size_1 installed at the table, one Size press reads range 3
of 3 in the info line with no command sent, a 3x3 shot pays the exact
1800 FE, the next press wraps to 1, the fortune square switches
fortune off at the base price, screenshots show the new controls,
SELFTEST fails on the observed buffer, and every earlier phase
unchanged. Package: 181 entries, 170065 B, sha256
5a14b5aeae42acb0ff8abc60f88de62a94a4c0a4e238601fd48da268a0c4e5fc.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Client half (deviation item 3 remainder: beam, laser sound loop,
particles, first-person model animation, held-use trigger and the
renderblock ghost). Gate first which client surfaces the pin stamps
for item-side rendering/animation hooks and the held-use tick route,
per part, against the slice-1 pulse model this port ships; land the
smallest faithful piece first (likely the held-use repeat or the beam
render) behind a screenshot leg read-open in the same hosted run.
Concrete assertion depends on the gated piece; for the beam: aiming a
charged gadget at a stone face renders the beam quad in the offscreen
frame (pixel readback at the aimed cells) while the same shot breaks
the stone at 200 FE; the no-gadget control frame shows no beam;
`SELFTEST=1` inverts the pixel expectation and must FAIL EXIT:1
naming the observed count. Hosted pipeline per the standing
GH-primary procedure (balance routing per dispatch).

## Client half: the laser beam (0.2.13, 2026-12-15)

The gadget now draws its beam: hold one and aim at a block within beam
range and the laser renders from the gadget to the aimed face, red
outer with a white core at upstream's default laser colours.
Evidence: `ports/_shared/evidence/mininggadgets/clienthalf/` (gate log
first, six hosted runs kept) and mirrored logs in
`ports/_shared/evidence/mininggadgets-e2e/`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted via `gh-slice.sh`
(balance routing decided GitHub for the full kind on every dispatch;
branch head `bec7d094`): acceptance run **49598193609** success.

### Gate verdicts per part

- Beam: expressible via `Hooks::submit_custom_geometry`
  (`WorldDrawContext::quads`, measurements precedent in-tree). Landed.
- Held-use: expressible (`ItemPart::use_duration` + `on_use_tick`
  exist) but deferred — it replaces the pulse model with upstream's
  per-tick dig countdown, a behaviour slice of its own.
- Sound: client play surface exists (`play_local_sound`) but the
  harness runs with audio off, so no audible proof is possible in
  this pipeline; deferred honestly rather than landed unprovable.
- Particles: no traced client spawn surface in this gate; deferred.
- First-person animation: `hand_drawn` hook exists; deferred (hand
  layer geometry work beyond this slice).
- Renderblock ghost: deferred — needs the held-use countdown redesign
  plus BE client submit; blocked on the held-use slice, not on a
  missing symbol.
- Standalone settings screen (prior slice): blocked(screen_click
  block_entity scope) stands.

### What landed (0.2.13)

- Pure rules: `beam_endpoint`/`beam_target` (held-gadget + hit ->
  face point), `view_axes` (Minecraft yaw/pitch basis),
  `beam_quad_corners`, colours (outer 0xFFFF0000, core 0xFFFFFFFF —
  upstream's default laser colours) and widths.
- Glue: `submit_custom_geometry` reads the local held stack and the
  crosshair pick each frame and submits crossed outer/core quads from
  a muzzle offset (forward/right/down from the eye, upstream's laser
  origin shift) to the hit face, depth-through-walls because the
  endpoint sits exactly on that face. Deviation: the beam shows
  while aiming (upstream: while use-tick mining with the ghost
  countdown — the pulse model has no continuous use moment); two
  crossed ribbon pairs instead of three additive textured quads (no
  flicker or UV scroll); colour fixed at upstream defaults (no
  per-gadget laser colour component).

### TDD and ladder

Red first: 69 passed, 1 failed (`test-red.log`), then 70 passed/2
failed (`test-red2.log` — view axes and quad corners). Green: **72
passed** (float axes compared with epsilon). Hosted ladder green
(fmt, test 72, clippy); local bare-cargo legs as recorded deviations:
test 72, clippy/fmt exit 0, build x2 byte-identical, check/fits/
verify exit 0. Registry main re-read at bump: only 0.2.1, 0.2.13
unused. Package: 181 entries, 173856 B, sha256
`914844d8b647cca9017da271dbb85d883433d335235b6cc2bafe35b97c55d08f`.
Hosted history (all kept): 49586619889 beam submitted Ok but 0 red
pixels through-wall depth and loose threshold both read stone texels;
49588307017 tight threshold still 0 (end-on line projects to ~nothing);
49589964548 lines still 0 (trace: held/hit/end all correct, batch Ok —
the end-on line itself was the invisible part); 49591693022/49592734925
trace runs (file trace proved held/hit/end/lines-Ok every sample);
49594203109 quads draw (33px in the inner crop, threshold missed);
49595407281 wide crop false-positived on chat/hearts (1369 vs 1170 —
both frames read-opened: beam present / absent as expected);
**49598193609 success** with the discriminating band+threshold
(330 vs 0, verified locally on the prior run's frames first).

### In-game proof (new bytes, phases W then V, U, T, N, M, L, K, J, I, A-H in one run)

Default leg (run 49598193609) **PASS + EXIT:0**: aimed frame first
capture `beam_pixels=330`; stone-held control frame `beam_pixels=0`;
the same shot then breaks the stone at 200 FE (cell air, buffer
9800). V/U/T/N/M/L/K/J/I/A-H and the control stay green in the same
run. SELFTEST leg **FAIL + EXIT:1** at phase W: `beam pixels: 330 red
pixels in the aimed frame, expected 0 (selftest inversion; the beam
really drew)`, naming the observed count.
Screenshots in the same run, read-opened: `beam.png` (sha256
`b404f88598d26c1ad66e03633fde5090b7228d98e1be244e2a38116bf8eabfe3`)
shows the red beam with white core from the gadget muzzle to the
stone face; `beamcontrol.png` (sha256
`42f6bdff25a3efefa3b48b608644c49a5b5a117e85ab8a1bc577946b363efe37`)
shows the same aim with stone in hand and no beam — both agree with
the pixel asserts (330 vs 0). The other three frames (filterscreen,
modtablemenu, settings) show the established table screen states.
Per protocol all PNGs were deleted locally after analysis (hashes in
the mirror manifest, kept as text); none is committed anywhere.
Coverage: beam draw/aim gating `tested` (unit + in-game pixel
differential); beam break price `tested` (200 FE same leg); held-use,
sound, particles, FP animation, ghost `not ported` per the gate
verdicts above.

### Changelog for 0.2.13

The gadget now shows its laser. Aim a held Mining Gadget at a block
within beam range and the beam renders from the gadget to the aimed
face — red outer glow with a white core in upstream's default laser
colours — and the shot you fire along it breaks the block at the same
200 FE as before. Proved in game on the hosted pipeline: the aimed
frame reads 330 beam pixels against zero in the stone-held control
frame, both frames read-opened and agreeing, the break pays 200 FE,
SELFTEST fails on the observed pixel count, and every earlier phase
unchanged. Package: 181 entries, 173856 B, sha256
914844d8b647cca9017da271dbb85d883433d335235b6cc2bafe35b97c55d08f.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Held-use trigger (deviation item 1: upstream mines a block per dig
countdown tick while the button is held; this port pulses per click).
Gate first the pin's held-use route (`use_duration` + `on_use_tick`
surfaces and their client prediction, plus how the dig countdown maps
to the existing `break_ticks` rule), then rebase the pulse model onto
per-tick firing while keeping the beam gating honest (beam only while
a use tick is actually mining). Concrete assertion: holding the use
for a fixed tick count under `ctl` breaks the aimed stone after its
dig countdown at the exact FE with the beam visible in the same
frame, and releasing mid-countdown breaks nothing and pays nothing;
`SELFTEST=1` inverts the buffer expectation and must FAIL EXIT:1
naming the observed buffer. Hosted pipeline per the standing
GH-primary procedure (balance routing per dispatch).

## Held use: pulse + countdown continuation (0.2.14, 2026-12-15)

Holding the button now keeps mining: the press pulse breaks the first
block as always, then each following block breaks only after its dig
countdown ticks complete, and releasing early pays nothing further.
Evidence: `ports/_shared/evidence/mininggadgets/clienthalf/` (gate log
+ helduse addendum first, seven hosted runs kept) and mirrored logs in
`ports/_shared/evidence/mininggadgets-e2e/`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. Hosted via `gh-slice.sh`
(balance routing decided GitHub for the full kind on every dispatch;
branch head `6211a367` lease chain): acceptance run **49640078327**
success (mirror repo resolution transient-failed; logs/shots retrieved
with the manual `gh run download` fallback).

### Gate cites and binding verdict

Upstream: use duration 72000 (`MiningGadget.java:221-223`); per tick
the plane is collected, hardness is floored from the plane average,
first sight replaces the cell with a ghost at that durability, later
ticks decrement it and charge+break at zero
(`MiningGadget.java:354-470`). Binding here (hybrid, stated
deviation): pulse-first (deviation 1 as rewritten above), then
`on_use_tick` accumulation against the existing `break_ticks`
countdown firing through the pulse path. Measured pin traps, each
named by a failed run below: a held mouse re-sends block uses (repeat
presses must not re-pulse — guarded by a repeat-freshness mark);
a manually started server use never stops at this pin (no stop API,
client never started one to release), so accumulation runs only
while repeats keep the mark fresh (within 2 ticks) and halts within
2 ticks of release; the client in-use state stays false under the
harness's serialized hold (beam trace held=false), so the beam keeps
its 0.2.13 held+aimed gate (aim-only deviation stands).

### What landed (0.2.14)

- Pure rule: `dig_step` (per-target accumulation, reset on change,
  fire at need, clear on no target).
- Glue: `use_duration` 72000 on the gadget Part; server-side
  `start_using_item` after each press pulse; `on_use_tick` resolves
  the player, gates on repeat freshness, accumulates against
  `break_ticks` for the aimed plane and fires through the existing
  pulse path at completion; `release_using` clears the pulse mark.
  Pulse routes (block click, air use) are unchanged apart from the
  repeat guard. No new commands, no component changes.

### TDD and ladder

Red first: 72 passed, 1 failed (`test-red-held.log` — dig_step), then
72 passed/2 failed for the quad rules in the beam slice's red cycle.
Green: **73 passed**. Hosted ladder green (fmt, test 73, clippy);
local bare-cargo legs as recorded deviations: test 73, clippy/fmt
exit 0, build x2 byte-identical, check/fits/verify exit 0. Registry
main re-read at bump: only 0.2.1, 0.2.14 unused. Package: 181
entries, 177443 B, sha256
`f6f48432f139af348b332b8d1c9d27ad6c7b4f93afba84fe443bbe327e9495ab`.
Hosted history (all kept): 49609542926 continuation chain-broke the
floor row (-800 in 2s); 49617746380 obsidian broke early (repeat
presses re-pulsed it); 49619405460 on_use_tick never fired (cancelled
click never starts a use — manual start added); 49622456006 manual
use never stopped (obsidian broke in the gap between legs);
49630994111 server_tick driver tail fired extras (V shot +2 cobble);
49634060051 fresh-mark design compiled but beam in-use gate read
false under the serialized hold; 49636329507 stone-behind-stone
ambiguous single-charge (two dig fires, one charge); **49640078327
success** (on_use_tick driver + 2-tick freshness gate + obsidian-near
geometry making cooldown refusal harmless retries).

### In-game proof (new bytes, phases X then W, V, U, T, N, M, L, K, J, I, A-H in one run)

Default leg (run 49640078327) **PASS + EXIT:0**: 2s hold — pulse breaks
the near stone, obsidian behind accumulates ~50 of 187 ticks, release
leaves it intact at buffer **9800** (only the pulse paid, quoted);
continuation hold — obsidian pulse-breaks (-200), far stone breaks
after cooldown+countdown (-200), buffer **9600** with both cells air.
W beam leg same run: aimed frame **330** red pixels vs stone-held
control **0**, break at 200 FE. V/U/T/N/M/L/K/J/I/A-H and the control
stay green. SELFTEST leg **FAIL + EXIT:1** at phase X: `the buffer is
9800 FE, expected 9700`, naming the observed buffer.
Screenshots read-opened: `beam.png` (sha256
`60646469715f163f778f608b155a20d89dae0ba9119162db73d922e19d2d8b6a`)
shows the beam from muzzle to stone face; `beamcontrol.png` (sha256
`5d12dc992a54218cc8bfb15c4cc2f17a6bee3ac1a4165f18575549490a0d34ec`)
shows the same aim with stone in hand and no beam — agreeing with
330 vs 0. Per protocol all PNGs deleted locally after analysis
(hashes here and in the mirror manifest); none committed anywhere.
Coverage: press pulse `tested` (all prior phases); countdown
continuation + release-pays-nothing `tested`; beam during held
continuation `tested` via the W frame + X charges in one run (beam
gate itself is aim-based per the deviation above); ghost countdown
visual `not ported` (item 2); sound/particles/FP `not ported`
(deferred verdicts in the clienthalf gate).

### Changelog for 0.2.14

Holding the button now keeps mining. The first block still breaks on
the click at its usual price; after that, each block behind it breaks
only once its dig countdown has ticked out while you keep holding —
and letting go mid-countdown breaks nothing and charges nothing, so
an interrupted second block costs you only the first. Precise charge
readbacks prove it: a 2-second hold on stone backed by obsidian pays
exactly 200 FE with the obsidian still standing, and a full hold
through the obsidian's cooldown into the stone behind pays exactly
400. The beam, settings, filter, extract and table legs are unchanged
and green in the same run; SELFTEST fails on the observed buffer.
Package: 181 entries, 177443 B, sha256
f6f48432f139af348b332b8d1c9d27ad6c7b4f93afba84fe443bbe327e9495ab.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Renderblock ghost (deviation item 2, the last gameplay-shaped client
remainder): upstream replaces each targeted cell with a ghost block
that draws the original, cracks down over its durability ticks and
regrows if aim leaves. Gate first the BE client submit route
(`block_entity_submit` geometry + block-state model drawing) and how a
ghost BE would coexist with the pulse-first break (the pulse breaks
instantly today — the ghost only has visual meaning under a
countdown-first model, so the gate must state whether ghost lands as
a pure visual overlay on the held countdown with the pulse removed
for continuation blocks, or stays blocked on that redesign). Concrete
assertion if expressible: during a held countdown on stone, the
offscreen frame shows the ghost block at the aimed cell with crack
overlay distinct from both air and stone (pixel readback quoted),
releasing before completion leaves the original block standing, and
completion breaks it at the exact FE; `SELFTEST=1` inverts the pixel
expectation and must FAIL EXIT:1 naming the observed count. Hosted
pipeline per the standing GH-primary procedure (balance routing per
dispatch).

## Renderblock ghost (0.2.15, 2026-12-18)

The ghost landed: while the held countdown runs on the aimed cell, that cell
is a `mininggadgets:renderblock` block entity that draws the original block
with its crack overlay and a ghost frame, and the release puts the original
block back without paying anything further. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`.

### Gate (re-derived at `7ec3f5b`)

Scoped goal, notes tail quoted: "Renderblock ghost (deviation item 2, the last
gameplay-shaped client remainder): upstream replaces each targeted cell with a
ghost block that draws the original, cracks down over its durability ticks and
regrows if aim leaves."

Upstream (`FINDINGS.md`, from `Direwolf20-MC/MiningGadgets` v1.18.8): "each
target is replaced by a `renderblock` ghost that draws the original block and
counts down. Its first durability is `floor(avg(hardness * 30 / toolSpeed) *
range)` ... unmined ghosts regrow after 10 ticks and reset. At 0 the ghost's
block entity posts `BlockEvent.BreakEvent`, rolls `Block.getDrops` ...".

Pin surfaces, per part (crates at `ports/_shared/sdk/7ec3f5b/crates/`):

- **Ghost block entity + client submit: PRESENT.** `BlockEntityPart::block_entity_submit`
  (`horizon-mod-vocab/src/hooks/block_entity_submit.rs`) runs once a frame per mod
  block entity in view; `BlockEntityDrawContext` (`host/draw.rs:352`) draws the
  original model with `block(BlockKey, properties)` (`:459`, vanilla's
  `submitBlockModel`), and `quad` (`:441`), `cube` (`:450`), `item`, `text`,
  `model`, `terrain_model` cover the overlay.
- **Payload sync: PRESENT.** `block_entity_update_tag`
  (`hooks/block_entity_update_tag.rs`) sends the BE compound to clients;
  `block_entity_ticks`/`block_entity_tick` (`hooks/block_entity_tick.rs`)
  tick it.
- **Declaration: PRESENT.** `Registrar::block_entity_type(id).blocks(&[..])`
  (`parts/block_entities.rs:154`) plus `block_entity_part`; the content block is
  declared like `minerslight.json`/`modificationtable.json`, with `render_shape:
  INVISIBLE` and `hardness: -1.0` precedented by
  `ports/compactmachines/data/compactmachines/horizon/block/machine_void_air.json`.
- **World writes: PRESENT.** `LevelRef::set_block` (already used by the freeze
  code), `host.block_entity(level, pos)` (`host/block_entities.rs:11`) and
  the `BlockEntityRef` handle's `merge_data(host, data)`
  (`host/block_entities.rs:116`); the original block key on the client is
  `Host::block_key` (`host/keys.rs:22`).
- **Verdict: expressible at this pin.** No blocked symbol. The countdown stays
  in the existing `dig_tick`/`dig_step` model, so the ghost is a visual on the
  held countdown and the press pulse for the first block is untouched (no
  countdown-first redesign). Subset landed: the aimed cell only (upstream
  ghosts every plane target); the original block's default state drawn (the
  pin exposes no property enumeration); no shrink/regrow animation.

### What landed (0.2.15)

- `src/ghost.rs`: the `renderblock` block entity half - an empty creation
  payload the placer merges into, `block_entity_ticks` true, the orphan
  regrow tick, the update tag (whole saved payload) and `block_entity_submit`
  (the original model plus a destroy-stage crack per face and the edge frame).
- `src/gadget.rs`: the `GHOSTS` map (level, cell) -> original state/id/stage/
  seen/player; place/restage/restore/restore-player and the server-tick sweep
  (a ghost idle for `GHOST_IDLE_TICKS` = 10 regrows). `dig_tick` places the
  ghost on the countdown's first tick and restores it when the countdown fires
  or the aim moves; `fire` restores every target's ghost before any break (all
  routes); `release_using` and the lost-use path restore the player's ghosts;
  `candidate` judges a ghost cell as the block it stands for.
- `src/runtime.rs`: pure rules - `ghost_stage` (0..9 from ticks/need),
  `ghost_shown`, `ghost_faces` (six inset unit faces), `GHOST_UV` (16 texels a
  side), `ghost_restore` (fired/moved/cleared), `ghost_edge_quads` (24 crossed
  ribbons).
- `data/mininggadgets/horizon/block/renderblock.json`: the ghost block, a
  barrel template with `render_shape: INVISIBLE`, `hardness: -1.0`, no item.
- `tools/read-ghost.py`: the frame differential reader (centre crop
  512,187 -> 793,381 measured on run 50156940226; summed channel delta > 48).
- `tools/e2e.sh` phase Q.

### Pin facts measured while porting

- A held mouse re-sends its block use every 4 ticks, so the old 2-tick
  freshness window reset the dig count every 4 ticks (`[mg-dig] ... ticks=1|2|3|1`
  in runs 49640078327 and 50165478188). `USING_FRESH_WINDOW` is now 6: the
  continuation count is continuous (`ticks=1..10+` in run 50225210324).
- The block atlas's sprite keys resolve in the **bare** `block/...` form in a
  block entity draw; the `minecraft:`-prefixed names returned 0 quads (run
  50165478188: `crack_quads=0 frame_quads=0`; run 50225210324: `bare`,
  `crack_quads=6`, `frame_quads=24`).
- `/data get block` refuses a mod block entity ("The target block is not a
  block entity", run 50156940226), so the payload is proven by what it draws,
  not by a command readback.
- A remembered ghost whose cell changed under it must never be restaged: run
  50165478188's X continuation read the obsidian hardness of a cell that was
  stone (the far stone never broke). `ghost_original` and `ghost_place` now
  check the cell really holds the ghost block.

### TDD and ladder

Red first (hosted): run 50144725900, `test result: FAILED. 73 passed; 4 failed`
(the four new ghost rules panicked `not yet implemented`), `EXIT:101`. Then the
compile red 50150851341 (5 errors: `block_entity_subscribed`, `GhostPart:
BlockPart`, three `JavaString`/`&str` mismatches), the one-test red 50155531968
(76 passed, 1 failed: the face-axis test assumed `axis = index / 2`), the e2e
red 50156940226 (`/data get block`), the fmt red 50162358765, and the e2e red
50165478188 (the stale ghost). Green: **78 passed**; hosted ladder green (fmt,
test 78, clippy); package built twice byte-identical, `check` and `fits` exit
0. Package: 185829 B, sha256
`88d53c30e7f1207ef36ea09915e8bf6d9b9792e68f2b14aa8fee05122d22985a`, version
0.2.15 inside.

Hosted history kept: 50144725900 (unit red), 50150851341 (compile red),
50155531968 (test red), 50156940226 (e2e red), 50162358765 (fmt red),
50165478188 (e2e red), 50170328760 (ladder + default e2e PASS; the SELFTEST
inversion fired at Q but the echo lacked the harness marker
`(selftest, must fail)`, so the job retried and failed), 50192657294 (Sengi
runner never picked it up in 4h1m, cancelled), **50225210324 success**.

### In-game proof (run 50225210324, phase Q then X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Default leg **PASS + EXIT:0**: mid-hold cell `mininggadgets:renderblock`; ghost
trace `block=minecraft:obsidian stage=4 model=true crack_sprite=bare
crack_quads=6 frame_sprite=bare frame_quads=24`; after release
`minecraft:obsidian`; ghost frame diff `ghost_diff_pixels=4470` in crop
512,187,793,381; buffer 9800 (only the press pulse paid). Every earlier phase
stays green in the same run, and the control leg (unmodded game) stays green.
SELFTEST leg **FAIL + EXIT:1** at phase Q: `(selftest, must fail) asserting the
mid-hold cell is NOT the ghost` / `FAIL: mid-hold cell reads
mininggadgets:renderblock, expected a not-ghost (selftest inversion; the ghost
really stood)`.

Visual: screenshots read-open 7 frame(s), sha256 ghost
`831e71d9c35fc1dfe53e265470f7c36d1d9436dd23d972b7c3515a05914aaec0`, ghostcontrol
`d2d7b4d65c325b1a668c3ca096aecc37aa6c3bcce3176b64472e91a421312f30`, beam
`0bf74c460f6db9ea9bfa4ed34296fd3891303138de6af2a148df6145afc862b9`, beamcontrol
`2277c7547e71d4d5481e53e837151c94daea9c4e4fef935956c1a5d3e911e640`, settings
`52dfc1269a4716ab4e2cdce8e182ff7502aa48bde2c51e6ec998da43ab1d5483`, filterscreen
`6119a0a282a97396485b31d0e5e39882815253c762f9603d7e2581399d097f8c`, modtablemenu
`b0bab67cfdab24dc2319f4bda3820261b82a274e40c51263265306c69c5cae3a`; verdict
recorded (the ghost frame shows the obsidian model with the yellow ghost frame
at the aimed cell while the control shows plain obsidian, agreeing with the
4470-pixel differential; beam vs beamcontrol agree with the beam differential;
the three screens show the established table states); PNGs deleted.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

Coverage: renderblock ghost `tested` (phase Q: mid-hold cell readback, frame
differential against the post-release control, SELFTEST inversion) - the
whole-plane ghost, exact state properties and the regrow animation stay
`not ported` (subset limits above).

### Changelog for 0.2.15

The gadget now leaves a ghost over the block it is counting down. While you
keep the button held, the cell shows the block's own model with a crack stage
that climbs and a ghost frame, and letting go before it finishes puts the
block back untouched - the ghost never pays for itself. The whole scenario is
proven in the same hosted run: the cell really reads the ghost block
mid-hold and the original after release, the frame differs from the plain
block, the buffer moves only for the press pulse, the SELFTEST inversion
fails on the observed ghost, and every earlier phase (held use, beam,
settings, filter, table, light, freeze, void, magnet, battery, break) stays
green. Package: 185829 B, sha256
88d53c30e7f1207ef36ea09915e8bf6d9b9792e68f2b14aa8fee05122d22985a.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Ghost fidelity beyond the subset: upstream ghosts every plane target and
restores the exact state properties, and its ghost shrinks/regrows. The pin
gives a canonical state text (`Host::block_state_string`, used by
accelerateddecay) and a `BlockEntityDrawContext::model`/`terrain_model` route;
gate first whether `block_state_id` parses that canonical text back (then the
ghost payload can carry the exact properties and survive a reload) and
whether one ghost BE per plane cell is affordable (the `collect` plane is
already computed in `dig_tick`). Concrete assertion: a 3x3 shot with
`size_1` leaves nine renderblock cells mid-countdown, each restored
property-exact on release (a `minecraft:oak_log[axis=x]` target comes back
`axis=x`, read by `ctl block`), with the frame differential and a SELFTEST
inversion. Hosted pipeline per the standing GH-primary procedure.

## Ghost fidelity: whole plane, exact state, shrink (0.2.16, 2026-12-18)

Ghosts every plane cell during the held countdown, carries the original
state's canonical text so the draw and a reload's regrow are property-exact,
and shrinks the ghost with the crack stage. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Pin Horizon
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. Registry at the
gate: GitHub `horizon-rust/horizon-mods` main entry head 0.2.14, GitLab
project 89912220 main entry head 0.2.1 (the gate log), no open PR/MR for the
id; 0.2.16 is unused in both.

### Gate (re-derived at 7ec3f5b)

- `Host::block_state_id` is `/setblock`'s parser (`BlockStateParser.parseForBlock`)
  and `block_state_string` its serializer (`BlockStateParser.serialize`)
  (`horizon-mod-vocab/src/host/block_states.rs:17-33`; the pin's
  `native_block_states.rs:204/212`), so the canonical text round-trips: the
  ghost payload can carry it and an orphan regrows from it after a reload.
- One ghost BE per plane cell is affordable: `GHOSTS` is keyed by
  `(level, cell)`, each cell is its own block entity, and the plane is
  already computed in `dig_tick` (`collect`).
- The draw route is `BlockEntityDrawContext::block(BlockKey, &[(&str, &str)])`
  (`host/draw.rs:459-467`), and `push`/`translate`/`scale`/`pop` are implemented
  by the game (`native_block_entity_draw.rs:499-528`).
- Verdict: expressible at this pin; no blocked symbol.

### What landed (0.2.16)

- `src/runtime.rs`: `state_text_parts` (the canonical text's id and properties),
  `ghost_scale` (full at stage 0, half at 9), `ghosts_to_restore` (the plane
  diff). The single-cell `ghost_restore` rule and its test are removed,
  superseded by the plane diff.
- `src/gadget.rs`: the `Ghost` record carries the canonical `text`;
  `ghost_write` writes `GhostState` beside the legacy `GhostBlock` id and the
  stage; `ghost_place` serializes the exact state at placement and restages the
  text; `ghost_tick` regrows from the text first (a pre-0.2.16 orphan falls back
  to its id's default state); `ghosts_of` lists a player's standing cells;
  `dig_tick` keeps the valid plane cells, ghosts every one of them, and takes
  back every standing cell the new plane no longer holds (a fired countdown
  keeps none).
- `src/ghost.rs`: the draw parses the text, draws the model with its exact
  properties (falling back to the default state on an unknown property),
  shrinks about the cell centre by `ghost_scale`, and traces `props=`.
- `tools/e2e.sh` phase P: whole-plane census, per-axis property-exact release,
  `ctl block` readback, frame differential, SELFTEST inversion; Mining Fatigue
  keeps the countdown (33 -> 101 ticks) past the hold and its post-release
  tail; the release waits 20 ticks before reading.
- `README.md` rewritten to the current port (it still described slice 1); the
  manifest and Cargo versions and descriptions to 0.2.16.

### TDD and ladder

Red first (hosted): run **50276317391**, `test result: FAILED. 77 passed; 4 failed`
- exactly `ghost_scale_shrinks_with_the_stage_and_never_vanishes`,
`ghosts_to_restore_drops_only_cells_that_left_the_plane`,
`state_text_parts_reads_the_canonical_form` and
`state_text_parts_refuses_a_malformed_text`, each `not yet implemented`;
`EXIT:101`, e2e skipped by `needs: ladder`.
Reds discarded on the way, each its own defect fixed: 50272218333, 50274138936
and 50275519468 (fmt diffs in the new test code), 50274963592 (`E0282` on an
unannotated `Vec::new()` in the new test), 50274676686 (queued on Sengi,
cancelled unstarted).
Green: **81 passed**, 0 failed, 0 warnings; fmt and clippy `EXIT:0`. Hosted run
**50276999165** succeeded end-to-end (e2e `PASS` + `EXIT:0`, SELFTEST `EXIT:1`),
but its package embedded the author repo's old README: `gh-slice.sh prepare`
carries the `Cargo.toml horizon-mod.toml src assets data tools` subset, not
`README.md`, and the package build embeds it. The README was therefore committed
to the test branch (`7f59943`) and the workflow re-run: final hosted run
**50280076462** success. Package built twice byte-identical: 188,387 B, sha256
`747b8ddd33070fa95f4cba6b503ea0cb80316cb1136b16f6b14aa40ea6dfb395`, `check` and
`fits` `EXIT:0`, deployed by `gh-slice.sh mirror`.

### In-game proof (run 50280076462, phase P then Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Default leg **PASS + EXIT:0**. P: mid-hold census
`{"mininggadgets:renderblock":9}`, released census
`{"minecraft:deepslate":9}`, `9 of 9 cells property-exact (3 per axis)`,
`ctl block` at the middle cell `minecraft:deepslate[axis=y]`, frame
differential `ghost_diff_pixels=10797` crop 512,187,793,381, draw trace
`props=[("axis", "x")] props=[("axis", "y")] props=[("axis", "z")]` - the
payload's canonical text parsed back into the exact properties. Q, X, W and
every earlier phase stay green (Q differential 14,280 px, beam 330 px, buffers
exact). SELFTEST leg **FAIL + EXIT:1** at P: `(selftest, must fail) asserting the
plane was not ghosted whole` / `FAIL: plane ghost: 9 of 9 cells stood mid-hold,
expected fewer (selftest inversion; the whole plane really ghosted)`.

Visual: screenshots read-open 9 frame(s), sha256 2f9878d6d98aa1e857a86c474358e09cbf5ceea4d4486bd278c007fd9a982f28 (ghostplane), a4f81fd2675cf6e09925a0671c859fea495a5afd2a44202ce46296588233c974 (ghostplanecontrol), 5e65a7722720347ae0433553990b3d75c3900c493b7f08a0bc89ed06090aa44e (ghost), 49f93eb8401a36f1bf05b7277d03d7c3ab6aa1b3a9e0d2567936e640406ea6a5 (ghostcontrol), c6a7854458ae9d79e56f3b9a8e0564fedc8fa72e8f8a1a9b462ef805c57a81e1 (beam), f8b49278a7cb378dee830e907dca9ffb7e4e1d3e335d16975fcfed861ef4c1d9 (beamcontrol), c111b009db8a630bfbaa576944b73ba7bfc44dc828f228da552f19bb2501f849 (settings), 81a6000d09e813764b6d84bc23a80a99c53c20da62a25c7af728b3b5edf73953 (filterscreen), 85a93d51b5ffe8ea971efc8b52d8101d6bf38865930e21604f8b5703ec361ca5 (modtablemenu), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said groundbox)); single backend: no other backend tried for the accepted run

Coverage: whole-plane ghost `tested` (P: nine-cell census, per-axis
property-exact release, frame differential, SELFTEST inversion); exact state
payload `tested` (P: props trace and `ctl block` readback; the orphan regrow
shares the same parse path and is unit-tested); shrink `tested` as a rule
(unit) and drawn in P's frame, not isolated by a pixel assertion; regrow
animation `not ported` (the idle sweep and the release restore the block
instantly - the earlier regrow item is behaviourally covered, the animation is
not).

### Changelog for 0.2.16

The ghost now covers the whole plane and remembers exactly what it covers.
While you hold the button, every block in the aimed plane stands as a ghost of
itself - the right model in the right orientation, cracking and shrinking as
its countdown runs - and letting go puts every one of them back exactly as it
was, properties included, paying nothing. Nine cells at once are proven in the
same hosted run: all nine read as ghosts mid-hold, all nine come back with
their own axis, the frame differs from the restored plane, the draw trace shows
axis x, y and z parsed from the ghost payload, and the SELFTEST inversion fails
on the observed nine. Package: 188387 B, sha256
747b8ddd33070fa95f4cba6b503ea0cb80316cb1136b16f6b14aa40ea6dfb395.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Ghost orphan regrow across a reload: the payload's canonical text is what a
saved world regrows from, and only the unit parse is proven - not a real
reload. Gate first how the harness saves and reloads a world (`ctl quit` then
`launch --world` on the same world dir) and whether a standing renderblock
survives the save (block entity NBT + its `block_entity_update_tag` on load).
Concrete assertion: mid-countdown on `minecraft:oak_log[axis=x]`, `ctl quit`
saves the world with the ghost standing; relaunching the same world leaves an
orphan `mininggadgets:renderblock` whose tick regrows `minecraft:oak_log`
with `axis=x` (read by `ctl block`), and `SELFTEST=1` inverts the expected
state so the leg FAILs EXIT:1 naming the observed state. Hosted pipeline per
the standing GH-primary procedure.

## Ghost orphan regrow across a save/reload (proof, 2026-12-18)

The 0.2.16 payload's canonical state text was only unit-proven; this slice proves it across a real save and reload, with no product change. Brief `var/migration/brief-slice-mininggadgets-topup.md`, report `var/migration/slice-mininggadgets-topup.md`. Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. Registry at the gate: GitHub `horizon-rust/horizon-mods` main entry head 0.2.14 with open PR #2897 carrying 0.2.16; GitLab project 89912220 main entry head 0.2.1 and no open MR for the id. **No version bump**: the slice changed the harness only (`tools/e2e.sh` phase R, `tools/ghost-saved.py`), so the delivered package is unchanged at 0.2.16, 188,387 B, sha256 `747b8ddd33070fa95f4cba6b503ea0cb80316cb1136b16f6b14aa40ea6dfb395` (the hosted build reproduced it byte for byte, `BUILD_CMP=identical`).

### Gate and design

- The ghost block entity keeps `GhostBlock`, `GhostState` (the original's canonical state text) and `GhostStage` in its saved chunk NBT; `ghost_tick` regrows an orphan from `GhostState` first (`src/gadget.rs`), and the in-memory `GHOSTS` map is empty in a fresh session, so that tick is the only writer that can restore the block after a reload.
- Harness facts measured this slice: the game folder is the launch's working directory (`launch_api.rs`: `saves/` under the game dir, default the working directory), so the world is found under the e2e `$SCRATCH`, not `HORIZON_HOME` (first hosted run 50295373646 stopped at `cp: cannot stat '/tmp/opencode/mininggadgets-home.FA9fT0/game/saves/MiningGadgetsE2E'` before this fix); `ctl save-all` flushes the standing ghosts synchronously, so the world is copied while the game still runs and the quit path's own restore cannot erase the evidence; region chunks are zlib by default, so `tools/ghost-saved.py` decompresses every referenced chunk before searching for the payload.
- The phase leaves a 3 x 3 plane standing as ghosts mid-hold (centre `oak_log[axis=x]`, eight obsidian, ~500-tick countdown under Mining Fatigue), saves and copies the world, scans the copy for the ghost payload, then relaunches the copy and asserts the regrown states.

### Hosted evidence (run 50297119932, branch head 425f50f)

Ladder green: fmt `EXIT:0`, unit `test result: ok. 81 passed; 0 failed` `EXIT:0` (0 warnings), clippy `EXIT:0`, package build x2 byte-identical (`BUILD_CMP=identical`), `check` `EXIT:0`, `fits` `EXIT:0`. E2E default leg `PASS` + `EXIT:0`; inverted SELFTEST leg `EXIT:1`.

Phase R, quoted from `e2e-human.log`:
- `mid-hold plane census: {"mininggadgets:renderblock":9}`
- `saved copy scan: chunks=941 ghost_state=2 oak_log_axis_x=1 files=13`
- `centre cell after reload: minecraft:oak_log[axis=x]`
- `plane census after reload: {"minecraft:oak_log":1,"minecraft:obsidian":8}`
- `orphan frame diff: ghost_diff_pixels=30774 frame=1280x720 crop=512,187,793,381`

The SELFTEST leg failed exactly at R's inversion (`e2e-selftest.log`): `(selftest, must fail) asserting the orphan did NOT regrow the oak log` / `FAIL: orphan regrow: the centre cell reads 'minecraft:oak_log[axis=x]', expected a not-regrown state (selftest inversion; the orphan really regrew)`.

Visual: screenshots read-open 11 frame(s), sha256 6ab96af476bb08e19aaeff6a31edcdcdd295bf04cff87b5abcc07ccd136473af (ghostorphan), d80b61c4ff8a2d08a32375a78a4887844b0dbad7be1a08492036fe2462686ede (ghostorphanrestored), f6cd5e0a97c774d22aa70a53ee2b0fac425b8a9aa111305140b9ef19ee3ffa5c (ghostplane), c051f0e8ec481958cd00ca4c4e7460e0b3748246b69e791eb135428642d68185 (ghostplanecontrol), f065f6485f9c9a1c022f50d72f6c1b280e370e768f9a6d7d2aabcf4fd551153f (ghost), 8ec74a8c72a67b349d29257e7831d2b1a8620c55e85b9e4d20b0b5ab0513bc4b (ghostcontrol), 46a044e51d341cd1a4f384bc4b2f6f20c4d2d2eb23bd8c95ebce9646175bc68d (beam), edd3b7ec4c625090348cea16fb5926a2ba7f1ea7cffb15d98f35a0f174118177 (beamcontrol), b3fb24429b0e551bec9803e0d5b3a718fc1262a5ffc9f7e2bc5eed4ae027a4d6 (settings), 40a0fb8aa15b446b3f679721066c0f0f9701e50e04d9f7db8b17d900225bd6ef (filterscreen), 7a72de6098289546fd70f00e2f6fdd2ebd21a143eaff6f88454884373c28e57a (modtablemenu), verdict recorded (the orphan frame shows the nine ghost cells with their frames, the restored frame the solid oak log and obsidian; the P/Q/W frames agree with their pixel asserts; the three screens show the established table states), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said groundbox)); single backend: no other backend tried for the accepted run

Coverage: orphan regrow across a real reload `tested` (R: saved-payload scan, per-cell census, exact `ctl block` state, frame differential, SELFTEST inversion); the regrow animation remains `not ported`.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Creative battery fill-on-install (the remaining battery gap recorded in the 0.2.3 section: upstream `ModificationTableCommands.java` insertButton lines 62-64 fill the buffer when a creative battery is inserted; the port derives the capacity from the tier but does not fill). Gate first the exact upstream fill amount and the extract/clear semantics against the port's `apply_insert`/`apply_extract`. Concrete assertion: `ctl chat "/mininggadgets upgrade battery_creative"` then the parsed `/mininggadgets info` line reads `2147483647/2147483647 FE` (capacity and filled buffer, the tier-4 `Integer.MAX_VALUE` capacity already in the pure rule); `upgrade clear` restores `10000/1000000 FE`; the no-battery control stays `1000000`; `SELFTEST=1` inverts the buffer expectation and must FAIL EXIT:1 naming the observed buffer. Hosted pipeline per the standing GH-primary procedure.

## Creative battery fill-on-install (0.2.17, 2026-12-19)

The 0.2.3 section's remaining battery gap is closed: inserting the creative battery fills the buffer, exactly as upstream's `insertButton` does. Brief `var/migration/brief-slice-mininggadgets-topup.md`; report `var/migration/slice-mininggadgets-topup.md`. Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. Registry at the gate: GitHub `horizon-rust/horizon-mods` main head 0.2.14 with open PR #2897 carrying 0.2.16; GitLab project 89912220 main head 0.2.1, no open MR for the id; so the next unused version is 0.2.17.

### Upstream semantics (re-read at `v1.18.8`, `37b5fcc8`, clone deleted)

- `ModificationTableCommands.insertButton` battery branch `:56-67`: `:61` `updatedMaxEnergy(power.getPower())` (the capacity becomes the tier's power, the stored charge clamped to it), `:62-63` when the inserted card's tier is `BATTERY_CREATIVE`'s `receiveEnergy(max - stored, false)` fills the buffer to the new capacity (`Integer.MAX_VALUE`), `:66` `setBatteryTier`.
- `extractButton` `:108-111`: tier 0 and `updatedMaxEnergy(UpgradeBatteryLevels.BATTERY.getPower())` puts the capacity back to 1,000,000 with the stored charge clamped.
- `EnergyStorageItemstack.java:28-34`: `updatedMaxEnergy` ends with `receiveEnergy(1, false)`, so upstream grants one free FE on every capacity change. The port does not reproduce that quirk (deviation below).
- Tier powers `UpgradeBatteryLevels.java:15-19`: base `Config.MININGGADGET_MAXPOWER` (1000000), battery1 2000000, battery2 5000000, battery3 10000000, creative `Integer.MAX_VALUE`.

### What landed

- `runtime::energy_after_insert(inserted, upgrades, before)`: clamp the charge to the new capacity; when the inserted card is a battery and the installed tier is creative, the buffer is the capacity.
- `runtime::energy_after_extract(upgrades, before)`: clamp to the restored capacity (extract and clear).
- Wired into every route that writes the upgrade list: `/mininggadgets upgrade <name>|clear` (the harness command), `/mininggadgets table insert|extract`, the table menu's shift-click insert and the screen's Extract button.
- Deviation: upstream's `updatedMaxEnergy` +1 FE is not reproduced; a capacity change never grants charge.

### TDD (hosted, red first)

Red run **50435285565** (branch head `5d99d98`, the stubbed tree): fmt `EXIT:0`; unit `test result: FAILED. 81 passed; 2 failed` `EXIT:101`, exactly `runtime::tests::inserting_the_creative_battery_fills_the_buffer` and `runtime::tests::removing_a_battery_clamps_the_buffer_to_the_restored_capacity`, each `not yet implemented`; the e2e job was skipped by the `needs: ladder` gate.

Green run **50444872999** (branch head `48fc910`): fmt `EXIT:0`, unit `test result: ok. 83 passed; 0 failed` `EXIT:0` (0 warnings), clippy `EXIT:0`, package build x2 `BUILD_CMP=identical`, `check` `EXIT:0`, `fits` `EXIT:0` (`7ec3f5b made for`). E2E default leg `PASS` + `EXIT:0`; the inverted SELFTEST leg `EXIT:1`.

### In-game proof (phase S first, then R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Phase S, quoted from `e2e-human.log`:
- no-battery control: `Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1, upgrades empty` and `capacity: 1000000 FE`;
- `upgrade reply: Mining Gadget upgrades: battery_creative, per block 0, range 1 of 1.`;
- after the install: `Mining Gadget: 2147483647/2147483647 FE, per block 0, range 1 of 1, upgrades battery_creative` with both `buffer: 2147483647 FE` and `capacity: 2147483647 FE`;
- after `upgrade clear`: `1000000/1000000 FE ... upgrades empty` (`capacity: 1000000 FE`, `buffer: 1000000 FE` - the full buffer clamped to the restored capacity);
- `mininggadgets energy 10000` reads back `buffer: 10000 FE` at `10000/1000000 FE`.

The SELFTEST leg failed exactly at S's inversion (`e2e-selftest-1.log`): `(selftest, must fail) asserting the buffer was NOT filled` / `FAIL: the buffer is 2147483647 FE, expected 10000`, `EXIT:1`. Every later phase (R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H) stayed green in the same run, and the unmodded control leg reads `items: none`.

### Package

0.2.17, **189,171 B**, sha256 `e173113ac9b2ccddfe8b87b4bcd6074539e3180c5eeea6667a28b5f019646ec1`; built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits` exit 0, deployed by `gh-slice.sh mirror` to `ports/mininggadgets/mininggadgets.hmod`.

Visual: screenshots read-open 11 frame(s), sha256 5e8701822887c2fefc3cd8666124ce01d9a6bd095ab8214db0e6f03887177e4c (ghostorphan), 5a52a5412259187e4b6d6111e49d48ef365c4ab2d6ec9d59bd6ac07d3afc6e53 (ghostorphanrestored), a0fc3a12ba6f2560f1fd1ad5b8a366dce7fee268ff34ec40dc516c258cc978d3 (ghostplane), 6dadb2fa5d080a8f4865ea32beec1c7341d5f0c0d03656c5836b3b94037d7280 (ghostplanecontrol), d06f5f8e7f4dd1a393698bea4039b50cd3d6d5fa9714e8a0126580b079008ddb (ghost), ae749613e6f2bc86e76ed1b0578412b41081478e3a8a8319abef45c0e7e03fb9 (ghostcontrol), 692cbb6ea30eabd57efd986eca078d2e555e85bfac8ca239c081e0ee2911ec37 (beam), 46fb9287d66afecd3c13839f06087b207c0602ecbbf6b07982e33ecba0181df1 (beamcontrol), ace6942a79e9ada345a6f77e542de38d87686142dcca754ce1848a70af22999f (settings), 74ff5119fcc7fdc1ace3402e5e3c8c9b2f6a4ffc603282da96c1504bd43909a5 (filterscreen), 759697f5320c231a73d941ecfbd7ac7a5fd3b0141a4f2d56db2e136c9a7c7c7e (modtablemenu), verdict recorded (phase S is asserted from the parsed info line and takes no frame; the orphan frames show the nine framed ghost cells then the solid oak log and obsidian plane; the plane and ghost frames agree with their censuses; the beam band holds the red laser line with its white core where the control band is empty (332 vs 0 pure-red pixels); the three screens show the table menu, settings controls and the filter screen with the cobblestone ghost slot), PNGs deleted

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full run=50444872999 runner_label=groundbox-2vcpu-ubuntu-2404); single backend: no other backend tried for the accepted run

Coverage: creative fill-on-install `tested` (S: no-battery control 1000000, 10000 FE set, creative install reply exact, buffer and capacity 2147483647/2147483647, clear restores 1000000 capacity and clamps the buffer to it, 10000 re-set reads back, SELFTEST inversion); the upstream `+1` FE on a capacity change is a recorded deviation (not reproduced). Every earlier coverage row stands re-proven by the same run's later phases.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The standalone settings screen: it is `blocked(screen_click block_entity scope)` at `7ec3f5b` (item 3's last family), so re-check it only at a pin that widens that scope. Concrete assertion if expressible: pressing the Size control on a held-gadget settings screen reads the cycled range back in the `/mininggadgets info` line with no command sent, and `SELFTEST=1` inverts that readback and must FAIL EXIT:1 naming the observed range.

## Standalone settings screen re-check (blocked, 2026-12-22)

Re-check of the blocked family at the unchanged campaign pin: no code changed and the delivered package stays 0.2.17 (189171 B, sha256 e173113ac9b2ccddfe8b87b4bcd6074539e3180c5eeea6667a28b5f019646ec1). Brief `var/migration/brief-slice-mininggadgets-topup.md`; report `var/migration/slice-mininggadgets-topup.md`. Gate evidence: `ports/_shared/evidence/mininggadgets/settingsscreen-7ec3f5b/gate.log` (written before any edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitLab project 89912220 main carries `mininggadgets` 0.2.1 only (kind native-mod, owners `["AdLf0208"]`), no open MR for the id; the GitHub mirror has no open `submit/mininggadgets-*` PR. No version decision was needed: nothing changed.

### Surface re-check (exact symbols at 7ec3f5b, `ports/_shared/sdk/7ec3f5b/api-source`)

- `screen_click` is still declared `scope = "block_entity"`, `key = "block"` (`crates/horizon-mod-vocab/src/hooks/screen_click.rs:14-18`), and its dispatch asks only block-entity parts keyed by the block (`generated/mod_api_generated.rs:11834-11836`: `for_hook(HookId::ScreenClick) ... .block_entity(|| Some(block))`).
- `fn screen_click` is a method of `BlockEntityPart` (`mod_api_generated.rs:10519` trait start, `:10597` the method). `ItemPart` (`:10769`) declares no screen/click/button hook; its only click-shaped hook is `on_left_click_entity` (a world click).
- `MenuPart` (`:11379-11476`) carries `menu_screen` (layout) and the slot hooks, no click/button hook.
- Adjacent surfaces that exist but do not widen the item screen's press scope: `ClientHost::mod_screen_open`/`mod_screen_close` (`host/screens.rs:77/81`, a client-only mod screen with no press-to-server channel); and the server-backed menu route `PlayerRef::open_mod_menu` (`mod_api_generated.rs:5135`) + `MenuPart::menu_screen` (`:11425`) + `Hooks::menu_clicked` (`:2329`), whose controls are slots/rows (the rftoolsstorage/transfer_labels shape), not upstream's custom button screen.

Verdict: **`blocked(screen_click block_entity scope)`** stands for the faithful standalone settings screen (upstream `MiningSettingScreen`: a custom client screen with button controls over the held item). The pin has not widened the scope. Coverage: standalone settings screen `blocked(screen_click block_entity scope)`; every other coverage row stands unchanged. No version bump (0.2.18 not created), no changelog.

Visual: headless (blocked(screen_click block_entity scope): no in-game leg ran), no frames, no visual claim

CI: backend=none (no pipeline dispatched: blocked re-verification with no product change and no hosted run); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Standalone settings screen as an item-opened menu screen (the adjacent route recorded above; the faithful custom screen stays blocked on `screen_click`'s block-entity scope). Gate first whether a blockless menu can be opened from the gadget's own `use_item` (rftoolsstorage tablet precedent: `PlayerRef::open_menu` from `ItemPart::use_item`) with a control slot whose click reaches `Hooks::menu_clicked` while the gadget stays in hand. Concrete assertion if expressible: sneak-use the held gadget opens the settings menu; pressing the Size control slot cycles the range and the parsed `/mininggadgets info` line reads the new range with no range command sent; the no-press control keeps the old range; `SELFTEST=1` inverts the expected range and must FAIL EXIT:1 naming the observed range.

## Standalone settings screen re-check #2 (2026-12-22)

Second re-gate pass over the blocked family at the unchanged campaign pin: no code changed and the delivered package stays 0.2.17 (189171 B, sha256 e173113ac9b2ccddfe8b87b4bcd6074539e3180c5eeea6667a28b5f019646ec1). Brief `var/migration/brief-slice-mininggadgets-topup.md`; report `var/migration/slice-mininggadgets-topup.md`. Gate evidence: `ports/_shared/evidence/mininggadgets/settingsscreen-7ec3f5b-r2/gate.log` (written before any edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitLab project 89912220 main carries `mininggadgets` 0.2.1 only (kind native-mod, owners `["AdLf0208"]`), no open MR for the id (`search=mininggadgets -> []`); the GitHub mirror main carries 0.2.17 as its newest version with no open `submit/mininggadgets-*` PR. No version decision was needed: nothing changed, 0.2.18 stays unused.

### Surface re-check (exact symbols at 7ec3f5b, `ports/_shared/sdk/7ec3f5b/api-source`)

- `screen_click` is still `scope = "block_entity"`, `key = "block"` (`crates/horizon-mod-vocab/src/hooks/screen_click.rs:14-15`), and its dispatch asks only block-entity parts keyed by the block (`generated/mod_api_generated.rs:11836`, `.block_entity(|| Some(block))`). `fn screen_click` is a `BlockEntityPart` method (`:10519` trait start, `:10597` the method).
- `ItemPart` (`:10769`) declares no screen/click/button hook (its only click-shaped one is `on_left_click_entity`, a world click); `MenuPart` (`:11379`) carries `menu_screen` (`:11425`), the slot hooks and `blockless_menu_still_valid` (`:11414`), no click/button hook.
- The payload route measured this pass (not part of the earlier verdict): a mod can open its own screen (`ClientHost::mod_screen_open`, `host/screens.rs:77`; "the screen hooks fire over it as over any other, so the mod draws it in `screen_render_post` and takes its clicks, scroll, keys and typing there"), take presses in `screen_mouse_button_pressed_pre` (client, no scope, cancellable), queue a serverbound payload from that shared host (`PayloadsClientHost::queue_payload_to_server`, `host/payloads.rs:54-66`), and handle it on the server (`PayloadRegistrar::play_to_server`, `payload/registrar.rs:113-126`) with `IPayloadContext::player()`/`server_host()` (`payload.rs:284-294`) to write the held stack. In-tree precedent: `ports/extradisks/src/storage_block.rs:1179` (the screen mouse press) calls `send_filter` (`:1164`) which queues the payload (`:1173`), the server handler owning the stack write; also `ports/rftoolsbuilder/src/support.rs:6966`, and mod screens in `ports/controlling`, `ports/glassential`, `ports/keybindbundles`.

Verdict: the **direct** `screen_click` route for an item screen stays **blocked(screen_click block_entity scope)** at this pin; the faithful standalone settings screen (upstream `MiningSettingScreen`, a client screen whose buttons send packets) is expressible by the mod-screen + serverbound-payload route. This pass changes no product bytes and does not implement it; that route is the next slice.

Visual: headless (evidence-only re-gate: no in-game leg ran, no code or package change), no frames, no visual claim

CI: backend=none (no pipeline dispatched: evidence-only re-gate with no product change and no hosted run); single backend: no other backend tried

Coverage: standalone settings screen `not ported` (route open: mod screen + serverbound payload; the direct `screen_click` route stays blocked by its block-entity scope). Every other coverage row stands unchanged.

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Standalone settings screen through the mod-screen + serverbound-payload route: open `mininggadgets`'s own screen from the held gadget's client `use_item` on sneak-use (upstream `MiningGadget.java:230-238`), draw the Size control and the upgrade toggles in `screen_render_post`, hit-test presses in `screen_mouse_button_pressed_pre`, queue a payload to a `play_to_server` handler that applies the existing pure rules (`next_mining_range`, `toggle_upgrade`) to the held gadget and re-syncs the stack. Concrete assertion: sneak-use the held gadget opens the settings screen; pressing the Size control cycles the range and the parsed `/mininggadgets info` line reads the new range with no command sent; the no-press control keeps the old range; `SELFTEST=1` inverts the expected range and must FAIL EXIT:1 naming the observed range. Hosted pipeline per the standing GH-primary procedure.

## Standalone settings screen re-check #3 (admission refused, 2026-12-22)

Third re-gate pass over the blocked family at the unchanged campaign pin: no code changed and the delivered package stays 0.2.17 (189171 B, sha256 e173113ac9b2ccddfe8b87b4bcd6074539e3180c5eeea6667a28b5f019646ec1). Brief `var/migration/brief-slice-mininggadgets-topup.md`; report `var/migration/slice-mininggadgets-topup.md`. Gate evidence: `ports/_shared/evidence/mininggadgets/settingsscreen-7ec3f5b-r3/gate.log` (written before any edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitLab project 89912220 main carries `mininggadgets` 0.2.1 only (kind native-mod, owners `["AdLf0208"]`), no open MR for the id; the GitHub mirror main carries 0.2.17 as its newest version with no open `submit/mininggadgets-*` PR. No version decision was needed.

### Surface re-check (exact symbols at 7ec3f5b, `ports/_shared/sdk/7ec3f5b/api-source`)

- The direct route is unchanged: `screen_click` is `scope = "block_entity"`, `key = "block"` (`crates/horizon-mod-vocab/src/hooks/screen_click.rs:14-15`) and dispatches only block-entity parts (`generated/mod_api_generated.rs:11836`); `fn screen_click` is a `BlockEntityPart` method (`:10597`); `ItemPart` (`:10769`) declares no screen/click/button hook and `MenuPart` (`:11379`) only `menu_screen` and the slot hooks.
- The alternate route is complete and precedented, not just symbol-present: a mod opens its own screen from the item's client use (`host/screens.rs:77 mod_screen_open`, `:159 mod_screen`), draws and takes clicks through `screen_render_post` / `screen_mouse_button_pressed_pre` (client, unscoped, cancellable), sends through `queue_payload_to_server` (`host/payloads.rs:62`) on a `play_to_server_typed` channel (`payload/registrar.rs:168`, `payload/typed.rs:480`), and the server handler can write the held stack (`IPayloadContext::player`/`server_host`, `payload.rs:284-292`). In-tree, `ports/rftoolsbuilder` drives exactly this shape in game: `ctl screen` reports `.screen == "mod"` for its card screen, `ctl click-at` presses its widgets, and the payload handler writes the held card (`support.rs:6835-7151`); `ports/extradisks` sends a filter payload from a screen press (`storage_block.rs:1164-1179`). The harness can sneak (`ctl key shift down|up`, `docs/horizon-ctl-commands.md:77`) and captures screenshots in the default leg (`tools/e2e.sh:262 --offscreen`, `:453 SHOT_DIR`, `:467 ctl screenshot`).

### Admission refused this pass

The red TDD tree (two stubbed pure rules plus their tests) was prepared and pushed to `test/github-actions-mininggadgets` (branch head cbe6679), then every eligible backend refused the dispatch: GitHub `circuit-open: queue-stalled ... run=50946324618 status=queued age=1808s` (cooldown 14348s remaining), Sengi `capacity-or-backlog (active 8/8 queued 0/4)`, Groundbox `quota-exhausted`, CircleCI `token invalid/suspended`; Cloudflare is artefact validation only and cannot run a slice. No operator bypass was used. The branch was reset to the delivered bytes (0874dc2) and the port sources restored, so no red run id and no green run id exist and nothing was recorded as proved.

Verdict: the direct `screen_click` route stays **blocked(screen_click block_entity scope)**; the mod-screen + serverbound-payload route is open and is the next slice, but it could not be attempted this pass for lack of hosted admission.

Visual: headless (evidence-only re-gate: no in-game leg ran; hosted admission refused, no code or package change), no frames, no visual claim

CI: backend=none (no pipeline dispatched: hosted admission refused - github circuit-open, sengi 8/8, groundbox quota-exhausted, circle token invalid; evidence-only re-gate, no product change); single backend: no other backend tried

Coverage: standalone settings screen `not ported` (route open: mod screen + serverbound payload; the direct `screen_click` route stays blocked by its block-entity scope). Every other coverage row stands unchanged.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Standalone settings screen through the mod-screen + serverbound-payload route (unchanged from the #2 proposal): open `mininggadgets`'s own screen from the held gadget's client `use_item` on sneak-use (upstream `MiningGadget.java:230-238`), draw the Size control and the upgrade toggles in `screen_render_post`, hit-test presses in `screen_mouse_button_pressed_pre`, queue a payload to a `play_to_server` handler that applies the existing pure rules (`next_mining_range`, `toggle_upgrade`) to the held gadget and re-syncs the stack. Concrete assertion: sneak-use the held gadget opens the settings screen; pressing the Size control cycles the range and the parsed `/mininggadgets info` line reads the new range with no command sent; the no-press control keeps the old range; `SELFTEST=1` inverts the expected range and must FAIL EXIT:1 naming the observed range. Hosted pipeline per the standing GH-primary procedure once admission reopens.

## Standalone settings screen (0.2.18, 2026-12-22)

The gadget's own settings screen landed through the mod-screen + serverbound-payload
route the previous re-gate opened: sneak-use opens the screen, its Size control cycles
the mining range and its nine squares toggle the toggleable upgrades, and the press is
applied to the held gadget by the server payload handler. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Gate evidence and its surface greps:
`ports/_shared/evidence/mininggadgets/settingsscreen-7ec3f5b-r4/gate.log` (written
before any edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest 0.2.17 (the
delivered bytes, sha `e173113a…`), GitLab project 89912220 main 0.2.1, no open
`submit/mininggadgets-*` PR; 0.2.18 unused.

### Gate (re-derived at 7ec3f5b, exact symbols)

- The direct item-screen route stays **blocked(screen_click block_entity scope)**:
  `screen_click` is `scope = "block_entity"`, `key = "block"`
  (`crates/horizon-mod-vocab/src/hooks/screen_click.rs:14-15`); `fn screen_click` is a
  `BlockEntityPart` method (`generated/mod_api_generated.rs:10597`); `ItemPart`
  (`:10769`) declares no screen/click/button hook and `MenuPart` (`:11379`) only
  `menu_screen` and the slot hooks.
- The alternate route is present: `ClientHost::mod_screen_open`/`mod_screen`
  (`host/screens.rs:77`, `:159`), `screen_render_post` (`ScreenRenderPostEvent { draw,
  screen }`, `mod_api_generated.rs:12578`), `screen_mouse_button_pressed_pre`
  (`:12596`), `PayloadsClientHost::queue_payload_to_server` (`host/payloads.rs:62`),
  `PayloadRegistrar::play_to_server_typed`, `IPayloadContext::player`/`server_host`
  (`payload.rs:286`, `:292`), and `PlayerHost::player_is_secondary_use_active`
  (`host/players.rs:586`) as the sneak read on both sides.

### What landed (0.2.18)

- `src/runtime.rs`: pure rules + tests - `SettingsPress` (`Size`, `Toggle(index)`),
  `settings_press_at` over `SETTINGS_SIZE_RECT` `[16, 28, 120, 14]` and
  `settings_square_rect(i)` `[10 + 13 i, 60, 12, 12]`, `settings_payload` /
  `settings_press_from_payload` (`size` / `toggle:<name>` round trip), `settings_apply`
  (Size cycles `next_mining_range` within the installed maximum; a toggle flips the
  named upgrade with the silk/fortune rule and clamps the range), and
  `settings_size_label` (upstream's `"Size: %1$d x %1$d"`).
- `src/gadget.rs`: `SETTINGS_SCREEN` `"mininggadgets"`, `SETTINGS_CHANNEL`
  `"mininggadgets:settings"`, the screen's local state (`SETTINGS_GUI`),
  `sneaking_client`/`sneaking_server`, `open_settings`, `settings_render` (panel, Size
  label, nine shaded squares), `settings_press` (local rule + queued payload),
  `register_settings_channel` and `apply_settings` (the server writes the held gadget's
  `mininggadgets:range` and `mininggadgets:upgrades` through `edit_held`). Sneak gates in
  `right_click` and `use_in_air` claim the click without firing.
- `src/lib.rs`: the two screen hooks wired and the channel registered in `register`.
- `tools/e2e.sh`: phase Y (sneak-use opens the screen; Size press 1 -> 3; off-control
  press changes nothing; info readback; SELFTEST inversion).
- `README.md` and both manifests to 0.2.18.
- Subset stated: the beam-range slider, size-mode cycle, visuals, precision, volume and
  freeze-delay controls remain `not ported` (no port components).

### TDD and ladder (hosted)

Red **50962349371** (branch head `b1deb0a`, the stubbed tree): fmt `EXIT:0`, unit
`test result: FAILED. 83 passed; 5 failed` `EXIT:101` - exactly
`settings_press_maps_the_size_button_and_the_toggle_squares`,
`settings_payload_round_trips_every_press`,
`settings_size_press_cycles_the_range_within_the_installed_maximum`,
`settings_toggle_press_flips_the_upgrade_and_clamps_the_range` and
`settings_size_label_is_upstreams_size_text`, each `not yet implemented`; the e2e job
was skipped by the `needs: ladder` gate. (An earlier red push 50960644115 was discarded
at fmt before the tests ran; its formatting diffs were applied.)

Green **50965633070** (branch head `c860aa1b`; `ROUTE_DECISION backend=sengi kind=full
runner_label=sengi-basic-4-ubuntu-2404`): fmt `EXIT:0`, unit `test result: ok. 88
passed; 0 failed` `EXIT:0` (0 warnings), clippy `EXIT:0`, package build x2
`BUILD_CMP=identical`, `check` `EXIT:0`, `fits` `EXIT:0` (`7ec3f5b made for`). E2E
default leg `PASS` + `EXIT:0`; inverted SELFTEST leg `EXIT:1`. Discarded green attempts
on the way, each a fmt/clippy defect fixed: 50964446519 (fmt), 50965035688 (clippy hex
literal grouping).

### In-game proof (run 50965633070, phase Y first then S, R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log`:
- `info before the press: Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 3, upgrades size_1, t=347`
- `sneak use-item: {"block":null,"block_before":null,"changed":false,"inventory_change":{},"ok":true,"screen":"mod"}`
- `screen after the sneak-use: mod`
- `size press click-at 86,35: {"ok":true,"screen":"mod"}`
- `off-control press click-at 86,50: {"ok":true,"screen":"mod"}`
- `info after the Size press: Mining Gadget: 10000/1000000 FE, per block 200, range 3 of 3, upgrades size_1, t=406`

The only range command in the leg is the pre-press `mininggadgets range 1`; the 3 is
the screen's. The off-control press at `86,50` is on the panel but on no control: a
second Size press would have wrapped 3 -> 1, so the unchanged readback is the
differential.

SELFTEST leg (`e2e-selftest.log`) **FAIL + `EXIT:1`** at Y:
`(selftest, must fail) asserting the range did NOT cycle` /
`FAIL: the range after the Size press is not the inverted 1: Mining Gadget: 10000/1000000 FE, per block 200, range 3 of 3, upgrades size_1, t=466`.

Coverage: sneak-use opening `tested` (screen `mod`); Size press `tested` (range 1 -> 3,
info readback); off-control press `tested` (no change); toggle squares unit-tested (the
press mapping, payload round trip and apply rule) and drawn in the frame, not pressed in
game; the direct `screen_click` item screen remains `blocked(screen_click block_entity
scope)`; sliders/size-mode/visuals/precision/volume/freeze-delay `not ported`.

### Package

0.2.18, **194692 B**, sha256
`cc82b4aee2d531e1cfa9b965ffc67554feb163f1434d3bc3ac8acf225182bbc9`, 183 files; built
twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits` `EXIT:0`,
deployed by `gh-slice.sh mirror` to `ports/mininggadgets/mininggadgets.hmod`.

Visual: screenshots read-open 12 frame(s), sha256 3f52d6b7900c105f751e02de1a027a072ab58ad6f82c9a659a94494b835ff313 (standalonesettings), a4dde79baa71f398878ad91c9512d8d3ec8af63efbbd8b3a5130bf2d27ee4bb9 (settings), 52a22fbf6dbe4742c93100eb5d8dfc23a1c274e852ebc9995cb3f3596e0663f4 (filterscreen), 6f7349ea27a568348744186148cd4e06096285d71a217f90237853adc41ab1d8 (modtablemenu), fd7f7df15bbb153f6763cdf99ffb21341ded3bf94394143a3e0ceb933c45ab05 (ghostorphan), f0bffb81318a05d124867f4d661599a77d7d2456111a044464543e181c80dca5 (ghostorphanrestored), 2b6087c1a22e4efe3d5725feb9ae65485d9e00592531652fde0c6dfa6c19a474 (ghostplane), ec9c7c822b7e94c740e8bbe88c31a856c97e892f472272c7e36d58c11d36a107 (ghostplanecontrol), eb0a2a3e626a8e140839c0c2aada76bcef0e37bb36af81ad46154c4047d2c21e (ghost), 128442503156c03d18087acaec7b149189ad9c96bf6a7f338e4e9b9b8556cb6a (ghostcontrol), d17d0cba9911e758fd10f1dcfcbba5ac81ef19e87fd6e5d8a92ebe140bb05ea0 (beam), d4c634fcf9e8c4b757e21f8e36151b9adb3c431fd241430fd3c90cf5bcc8c597 (beamcontrol), verdict recorded (the new settings panel shows "Size: 3 x 3" and the nine squares after the press; the table screens show the established states; the ghost and beam frames agree with their censuses and pixel differentials), PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

### Changelog for 0.2.18

The gadget now has its own settings screen: sneak-use it to open a panel with the
Size control and one square per toggleable upgrade. Size cycles the mining range
through what your installed size upgrades allow (1 -> 3 -> 5, wrapping), and a square
switches that upgrade on or off, silk and fortune still turning each other off. Every
press is applied by the server to the gadget in your hand, so what `/mininggadgets
info` reads is the real stack. Proved in game on the hosted pipeline: a sneak-use
opened the screen (state `mod`), one Size press moved the readback from `range 1 of 3`
to `range 3 of 3` with no range command sent, an off-control press changed nothing, the
frame was read-opened, and SELFTEST failed on the inverted range naming the observed
3, with every earlier phase unchanged. Package: 183 files, 194692 B, sha256
cc82b4aee2d531e1cfa9b965ffc67554feb163f1434d3bc3ac8acf225182bbc9.

## Next slice

The settings screen's remaining controls, starting with the beam-range slider
(upstream `MiningSettingScreen`'s range slider; the port has `MIN_BEAM_RANGE` as a
constant and no beam-range component). Gate first whether the mod screen can host a
draggable slider at this pin (`screen_mouse_button_pressed_pre` +
`screen_mouse_button_released_pre` are both available and the press event carries the
mouse point) and where the beam range should live (a new `mininggadgets:beam_range`
component read by the air-use ray-cast and the beam draw). Concrete assertion:
dragging the slider to its left end on the settings screen makes `/mininggadgets
info` read the shortened beam range with no command sent, and a shot at a block beyond
it breaks nothing while the same block within it breaks at 200 FE; the no-drag
control keeps the default; `SELFTEST=1` inverts the expected range and must FAIL
EXIT:1 naming the observed value. Hosted pipeline per the standing GH-primary
procedure.

## Beam-range slider (0.2.19, 2026-12-22)

The settings screen's beam-range slider landed: its track is a real draggable
control (press, drag, release), the value lives in the new
`mininggadgets:beam_range` component, and the air-use ray-cast, the held-use
ray-cast and the beam draw read it. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/beamrange/gate.log` (written before any
edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.17, no open `submit/mininggadgets-*` PR; GitLab project 89912220 no open
merge request for the id; 0.2.18 is the verified queued package, so the next
unused version is 0.2.19.

### Gate (re-derived at 7ec3f5b, exact symbols)

- Slider surface **present**: `screen_mouse_button_pressed_pre`,
  `screen_mouse_button_released_pre` and `screen_mouse_dragged_pre` are client,
  unscoped, cancellable hooks whose event carries `screen: &ScreenView`;
  `ScreenView.mouse` is "the pointer in GUI pixels ... from the window's top
  left" (`crates/horizon-mod-vocab/src/client/types.rs:917-918`). The harness
  drives a real drag with `ctl drag-at X Y X Y...` ("press at the first GUI
  point, move through the others, release at the last",
  `docs/horizon-ctl-commands.md:98-99`).
- Upstream (public repo `Direwolf20-MC/MiningGadgets` at v1.18.8,
  `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, clone read in place and deleted
  after the gate): `MiningSettingScreen.java:32,50,129-133` the
  `ExtendedSlider` 1..`getBeamMaxRange`, `:242` `ChangeRangePayload` on close,
  `:267-269` the wheel over it; `MiningProperties.java:112-125`
  `beam_range`/`max_beam_range`, default `MIN_RANGE = 5`;
  `MGDataComponents.java:32-33` both persistent int components;
  `UpgradeTools.java:211-213` `getMaxBeamRange(tier) = (tier + 1) * 5`
  (lang `tooltop.mininggadgets.range`: "Extends the range by 5 with each
  tier"); `PacketChangeRange.java` writes the held stack; the range is read by
  `MiningGadget.java:286`/:422 and by `BlockOverlayRender.java:32` /
  `RenderMiningLaser.java:44`.
- Verdict: **expressible**, no blocked symbol.

### What landed (0.2.19)

- `mininggadgets:beam_range` in the gadget's `minecraft:custom_data` (int,
  absent = 5), registered in `component_types` beside upgrades and range.
  `read_beam_range` clamps 1..=`(tier + 1) * 5` from the installed size
  upgrade; `write_beam_range` stores the default as no key, as `write_range`
  does.
- Pure rules: `SETTINGS_BEAM_SLIDER` `[16, 44, 120, 10]`, `beam_max_range`,
  `beam_from_slider`, `beam_slider_x` (its inverse), `beam_press_at`,
  `SettingsPress::Beam(i32)` and the `beam:<n>` payload round trip.
- The screen: the track draws under the Size label with its knob and
  `Beam range: N of M`. A press on the track starts a drag
  (`SETTINGS_DRAG`), `screen_mouse_dragged_pre` follows the pointer, and
  `screen_mouse_button_released_pre` sends the final value on the existing
  settings channel; the server clamps it and writes only the beam component.
- Reads: the air-use ray-cast (`use_in_air`), the held-use ray-cast
  (`dig_tick`) and the beam draw (`submit_custom_geometry`) all pick with the
  stack's beam range instead of the constant.
- `/mininggadgets info` gained `beam N` after the upgrade list (the e2e's
  substring patterns all end at the list, so they still match).
- Deviations: the direct block click is not beam-clipped (it fires at the
  aimed face without a looking-at ray - the pre-existing route; upstream's use
  tick clips every route); the slider applies on release instead of upstream's
  screen close; the maximum is derived from the size tier instead of a stored
  `max_beam_range` component, so a range-card insert/extract does not force the
  beam to max/min - every read re-clamps it.

### TDD and ladder (hosted)

Red **50972159845** (Sengi; branch head `6f3bf25`): fmt `EXIT:0`, unit
`test result: FAILED. 89 passed; 5 failed` `EXIT:101` - exactly
`beam_max_range_grows_five_per_size_tier`,
`beam_slider_maps_track_points_to_values`,
`beam_slider_knob_is_the_inverse_of_the_track_mapping`,
`beam_press_hits_only_the_slider_track`, `settings_beam_payload_round_trips` and
`the_beam_range_round_trips_and_clamps_to_the_size_tier`, each
`not yet implemented`; the e2e job skipped by the `needs: ladder` gate.

Green **50977187558** (GitHub push run for the prepared head `dd32737`,
`ubuntu-24.04`; the explicit dispatch was admission-refused with the GitHub
circuit open and the push twin of the same head is the run): fmt `EXIT:0`,
unit `test result: ok. 94 passed; 0 failed` `EXIT:0`, clippy `EXIT:0`
(0 warnings), package x2 `BUILD_CMP=identical`, `check` `EXIT:0`, `fits`
`EXIT:0`, e2e default `PASS` + `EXIT:0`, inverted SELFTEST leg `EXIT:1`.

Discarded on the way, each kept in the evidence tree:
50974192743 (fmt: three hunks in `gadget.rs`, applied);
50974830858 (ladder green, e2e failed at Z: `cannot aim at the beam-range
stone` - `look-at-block` refuses a block outside the lowered block reach, so
the harness now aims with the point form `ctl look-at`).

### In-game proof (run 50977187558, phase Z then Y, S, R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log` (the far stone at `X0+4`, block reach lowered to 2
so the server's +1 buffer is an effective 3 against the ~3.6 distance: the
block click cannot fire, the beam can):

- `info before any drag (the no-drag control): Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1, upgrades empty, beam 5, t=460`
- default-beam shot at it: block air, `buffer: 9800 FE`
- `sneak use-item: {... "screen":"mod"}`
- `drag-at 130,48 -> 16,48: {"ok":true,"screen":"mod"}`
- `info after the left-end drag: Mining Gadget: 9800/1000000 FE, per block 200, range 1 of 1, upgrades empty, beam 1, t=554`
- shortened-beam shot at the same block: still `minecraft:stone`, `buffer: 9800 FE`
- `drag-at 16,48 -> 130,48: {"ok":true,"screen":"mod"}`
- `info after the right-end drag: Mining Gadget: 9800/1000000 FE, per block 200, range 1 of 1, upgrades empty, beam 5, t=638`
- restored-beam shot: block air, `buffer: 9600 FE`

No beam or range command was sent in the legs; the only writes are the slider's
payloads. SELFTEST leg **FAIL + `EXIT:1`** at Z:
`the beam range after the left-end drag is not the inverted 5: Mining Gadget:
9800/1000000 FE, per block 200, range 1 of 1, upgrades empty, beam 1, t=550`.

Visual: screenshots read-open 13 frame(s), sha256 bcfd667d90d7400be6da5bd4e059f3634d11912e75c7f87e503823069050bf84, 2b72ef60a908734489daec1ad0cb1822046a8c44f18b4d5bd324f0b09a44c26f, 0ecc40509c41d26b4a9456faf91e5b3f5a66dd3926ed44d1bd875526b0a02ef4, bfeeca8b2c459488c3c65aeeb5d52f8054b3bc0f50f5988ccc98d107348bc1b6, fbbb7bdc096b290f89df41165b78b33f3e7bd795e5ec06b7c3a89eb65ae28a65, 4db28b8035d7927548df401fbbd8fa2225e07d705368d77cb1e03250e8a01590, 1ab0b270fdc496d2ee00dfade1ee49b14670b102a6db95883d4a264e835e5ba6, c69dcba46d253e87c9ee3018399c62cb6d5e571f560c6129286ddb7d510319a8, 2a60d6bcda3b220af8dd1f77c204ff69d2c7a0b76c464e45355e6774fceeedf9, 04110162dbe9eba8e8c7a99219f14b79edbd5b74ade609597dbb73102d18ead8, 756661d495bceaaaf47668f6ef67d519eb56fd07e04f02e6c0e9981633c61b20, a3458bd2eed8c7f55ac6e70a9eafe0eca7398e8a59801ac42b2bf2e4968b894f, e397eeb8a9b096c0e27a9eebbde36b97b055fdda0f1b30106098f2dc8bdeb64a, verdict recorded (beamrange: slider knob at the left end, "Beam range: 1 of 5", Size 1 x 1; standalonesettings: Size 3 x 3 and "Beam range: 5 of 10"; the table screens, ghost and beam frames agree with their parsed censuses/differentials), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

Coverage: beam-range component codec `tested` (unit: default absent, round trip, clamp to the size tier, floor); slider mapping/knob/press `tested` (unit tables); the drag's press/drag/release and the server write `tested` in game (Z: beam 5 -> 1 -> 5, no beam command); the shortened beam gating the air-use shot `tested` in game (block survives, no FE) and the restored beam breaking it at 200 FE; the beam draw reading the range is covered indirectly (the W phase stays green at the default; a shortened-beam frame is not isolated); block-click beam clipping `not ported` (deviation above). Every earlier coverage row stands re-proven by the same run's later phases.

### Package

0.2.19, **198019 B**, sha256
`dffe4ae698dad4eeba1159a51fa4e810bc39018e92bb0b59721025c0b261c31f`, 183 files;
built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits`
`EXIT:0`, deployed by `gh-slice.sh mirror` to `ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.19

The gadget's beam length is now yours to set. Its settings screen (sneak-use) hosts
the beam-range slider between the Size control and the upgrade squares: drag it and
the beam shortens or lengthens from 1 to the tier your size upgrades allow (5 by
default, +5 per size tier), and the value is written to the gadget itself as its
beam-range component, so the beam draw, the air-use ray-cast and the held-use
ray-cast all obey it. Proved in game on the hosted pipeline: a stone placed beyond
the shortened beam survives a shot with the buffer untouched while the default beam
breaks it for 200 FE, dragging back restores the break, the info line reads the range
with no command sent, and SELFTEST fails naming the observed range. Package: 183
files, 198019 B, sha256
dffe4ae698dad4eeba1159a51fa4e810bc39018e92bb0b59721025c0b261c31f.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Size-mode cycle (0.2.20, 2026-12-22)

The settings screen's Mode control landed: a press cycles the mining plane's
shape Automatic -> Normal Mode -> 2 Down (Pathways), the choice lives in the new
`mininggadgets:size_mode` component, and both mining routes (the press pulse and
the held tick) read it. Brief `var/migration/brief-slice-mininggadgets-topup.md`,
report `var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/sizemode/gate.log` (written before any
edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.17, open PR #3573 for 0.2.18; GitLab project 89912220 no open merge request
for the id. 0.2.18 and 0.2.19 are queued snapshots (batch15 / append to
#3573) and were not touched; the next unused version is 0.2.20.

### Gate (re-derived, exact symbols)

- Upstream (public repo `Direwolf20-MC/MiningGadgets` at v1.18.8,
  `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, clone read in place and deleted
  after the gate): `MiningProperties.java:55-69` the `SizeMode` enum with its
  tooltip key, `:196-205` `nextSizeMode` (absent -> NORMAL, else the ordinal
  wraps) and `getSizeMode` (default AUTO); `MiningSettingScreen.java:117-124`
  the Mode button is added only when `maxMiningRange > 3`, each press sends
  `ChangeMiningSizeModePayload`; `PacketChangeMiningSizeMode.java` writes the
  held stack; `MiningGadget.java:427` passes the mode into `collect`;
  `MiningCollect.java:49-63` the mode branch applies only when the face is not
  vertical and `range > 3`.
- Jar census (`mininggadgets-1.18.8.jar`): the `SizeMode`, screen,
  payload and packet classes are present.
- No new pin hook: the mode is another `minecraft:custom_data` key declared in
  `component_types` (already stamped), and the screen press path is the one
  0.2.18/0.2.19 proved. Verdict: **expressible**, no blocked symbol.

### What landed (0.2.20)

- `mininggadgets:size_mode` in the gadget's `minecraft:custom_data`, a string
  `auto`/`normal`/`pathway` (absent or unknown = auto), registered in
  `component_types`. `write_size_mode` stores the default as no key, as
  `write_range` does.
- `SizeMode::{next,name,label,from_name}`: the ordinal cycle, the stored names
  and the jar's tooltip labels ("Automatic", "Normal Mode", "2 Down
  (Pathways)").
- The screen: `SETTINGS_MODE_RECT` under the Size button, `Mode: <label>`
  drawn, a press queues `SettingsPress::Mode` ("mode") on the existing
  settings channel and cycles the local copy. The beam slider moved down
  (`SETTINGS_BEAM_SLIDER` y 44 -> 60), the toggle squares to y 74 and the hint
  to y 90.
- The server's payload handler reads the stored mode, takes its next and
  writes only that component. `fire` and `dig_tick` pass the stored mode into
  `collect` instead of the constant `Auto`.
- `/mininggadgets info` gained `mode <name>` after the beam range (the e2e's
  substring patterns still match, they end at the upgrade list or at `beam N,`).
- Deviation: upstream adds the Mode button only when the maximum range is
  above 3; the port draws and accepts it always (the mode is ignored by
  `collect` below range 4 either way).

### TDD and ladder (hosted)

Red **50985962813** (GitHub, `ubuntu-24.04`, branch head `7d30071`): fmt
`EXIT:0`, unit `test result: FAILED. 94 passed; 5 failed` `EXIT:101` - exactly
`gadget::tests::the_size_mode_round_trips_and_defaults_to_auto`,
`runtime::tests::mode_press_is_the_mode_rect`,
`runtime::tests::mode_payload_round_trips`,
`runtime::tests::settings_mode_press_changes_neither_range_nor_upgrades` and
`runtime::tests::size_modes_cycle_and_name_themselves`, the stubs `not yet
implemented` (the rect test on its moved-coordinate assertions); the e2e job
was skipped by the `needs: ladder` gate. An earlier red push **50984758788**
was discarded at fmt (one `assert_eq!` rustfmt collapses); its hunk was applied.

Green **50990690996** (Sengi, `ROUTE_DECISION backend=sengi kind=full
runner_label=sengi-basic-4-ubuntu-2404`): fmt `EXIT:0`, unit `test result: ok.
99 passed; 0 failed` `EXIT:0`, clippy `EXIT:0` (0 warnings), package x2
`BUILD_CMP=identical`, `check` `EXIT:0`, `fits` `EXIT:0` (`7ec3f5b made for`),
e2e default `PASS` + `EXIT:0`, inverted SELFTEST leg `EXIT:1`. An intermediate
green **50988367267** carried the same product bytes before the mode-restore
press was added; it is superseded by 50990690996, and its shots were swept.

### In-game proof (run 50990690996, phase 0 first then Z, Y, S, R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log` (size_2 = range 5, wall on the aimed west face,
aimed at y=102):

- `info before any press (the no-press control): Mining Gadget: 10000/1000000 FE, per block 200, range 5 of 5, upgrades size_2, beam 5, mode auto, t=232`
- `info after the first Mode press: Mining Gadget: 10000/1000000 FE, per block 200, range 5 of 5, upgrades size_2, beam 5, mode normal, t=287`
- `normal census: y100=5 y101=5 y102=5 y103=5 y104=5 y105=0` then `buffer: 5000 FE`
- `info after the second Mode press: Mining Gadget: 10000/1000000 FE, per block 200, range 5 of 5, upgrades size_2, beam 5, mode pathway, t=402`
- `pathway census: y100=0 y101=5 y102=5 y103=5 y104=5 y105=5` then `buffer: 5000 FE`
- `info after the restore press: Mining Gadget: 5000/1000000 FE, per block 200, range 5 of 5, upgrades size_2, beam 5, mode auto, t=505`

The only mode writes are the three Mode presses (no mode command exists); the
census rows are the shapes `collect` makes: Normal centred on the aimed cell,
Pathway shifted up (upstream's up 3 / down 1) - and both shots broke exactly 25
stone blocks for 5,000 FE, so the count alone could not tell them apart and the
rows do. The third press restores Auto so every later phase starts from the
default (its frames read `mode auto`).

SELFTEST leg (`e2e-selftest-1.log`) **FAIL + `EXIT:1`** at 0:
`the Normal census is not the inverted Pathway census: y100=5 y101=5 y102=5 y103=5 y104=5 y105=0`.

Visual: screenshots read-open 14 frame(s), sha256 4c2130d6a19aa1b7baff012cfdc50ad96ecfb1933cdd66298e162d20e795d422, 2d45fce63af5993582c5202d7ea3a42e33152f1590b0a1265a2be2c17c44af9a, 0f0278a6e59736ef189f45ab79795b08c0baa658b50e7144d831cd83453bd1e5, fbe471b775a17bda62a5cfd9280021dc401cb5fa5f23508249b29023f2817ac2, cf8fe7230a22d4ca5c39a6590a46983ee90771e9bceaa2e0035d0978f4e10a4c, 0e6aef0a9b3176d99c0b4558016003b074ec9ac4c57a0ca6d29580310812da9b, 699ee09d292353f9a6df69ff92c8e881856a8d9318b6a40e80a86aea1d60d51c, 3205e1b3f5eb4a6303f50e26630e2c264f0602133e2d6560d9079b3332e3701e, 184d867e8ce2cbff4a5d63a4451ac65c5bb97d552f73e8761f9708b0ec2ba0fa, 165506e89a4447f10f1358cabc2ad9659254be3982ec1f831de78bf083d222b4, 7b9732d39394d56b8147fe74e54a6e16421707278dccb2ca5c03040ff7edc6b1, 567af73b69e176ec4a4f8d6ca733bc148ff14ba7e5e07d10bd3f08fbb4f0342a, 6e6c1728a9cec22c92365a513d315c011b8cfa3b454a77e0f29a6aa9bdc71c01, a6b49ad3427f79e4fab4f3d5068a637f2010aae074bf77618c07365fada63e43, verdict recorded (sizemode shows "Mode: Normal Mode" at Size 5 x 5 after the press; standalonesettings and beamrange show "Mode: Automatic" after phase 0 restored it; the table screens, beam and ghost frames agree with their parsed states/censuses/differentials), PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404); single backend: no other backend tried

Coverage: size-mode component codec `tested` (unit: default absent, round trip, unknown name, non-string); the mode cycle/names/labels `tested` (unit); the Mode rect and payload `tested` (unit); the server write `tested` in game (0: auto -> normal -> pathway -> auto, no mode command); the plane shape read by the mining route `tested` in game (the Normal and Pathway row censuses at 25 blocks / 5,000 FE each); the mode read by the held tick is the same `collect` argument, covered indirectly (the held-use phases stay green at the default). Every earlier coverage row stands re-proven by the same run's later phases.

### Package

0.2.20, **199607 B**, sha256
`0845a7dea2f5b3687335636e3c092d81231a584707d8fd6d4578b25cbfe1883a`, 183 files;
built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits`
`EXIT:0`, deployed by `gh-slice.sh mirror` to
`ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.20

The plane your gadget mines can now change shape. Its settings screen (sneak-use)
gained a Mode control beside the beam slider: each press cycles Automatic ->
Normal Mode -> 2 Down (Pathways), and the choice is written to the gadget itself
as its size-mode component, so every shot and every held tick uses it. Normal
keeps the square centred on the block you aim at; 2 Down shifts it up, the
Pathway shape; Automatic does that only when you aim near your feet. Proved in
game on the hosted pipeline: with a 5 x 5 wall aimed at, Normal mined the
centred rows (y100..104) and Pathway the shifted ones (y101..105), 25 blocks and
5,000 FE each, the info line read each mode with no command sent, the mode was
restored to Automatic afterwards, and SELFTEST failed naming the observed
census. Package: 183 files, 199607 B, sha256
0845a7dea2f5b3687335636e3c092d81231a584707d8fd6d4578b25cbfe1883a.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Precision-mode toggle (0.2.21, 2026-12-22)

The settings screen's Precision control landed: a press flips the new
`mininggadgets:precision` flag, and while it is on a held use ends after the
first plane instead of continuing into the plane behind it. That is upstream's
precision-mode button plus the `stopUsingItem` in its block countdown. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/precision/gate.log` (written before any
edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.18, no open `submit/mininggadgets-*` PR; GitLab project 89912220 no open
merge request for the id. 0.2.19 and 0.2.20 are queued snapshots (batch tail)
and were not touched; the next unused version is 0.2.21.

### Gate (re-derived, exact symbols)

- Upstream (public repo `Direwolf20-MC/MiningGadgets` at v1.18.8,
  `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, clone read in place and deleted
  after the gate): `MiningProperties.java:35,152-157` the `precisionMode`
  component (default false); `MGDataComponents.java:37` `precision_mode`
  DataComponentType<Boolean>; `MiningSettingScreen.java:37,69,140-144` the
  Precision button flips the local flag and sends `TogglePrecisionPayload`;
  `PacketTogglePrecision.java:17-22` toggles the held stack's component;
  `MiningGadget.java:491-493` when a ghost's durability reaches 0 it charges
  the block and, if precision, `setCanMine(false); player.stopUsingItem();`
  (`:257-260` refuses a use while canMine is false; `:584-600` releaseUsing
  resets it).
- Pin surface: the flag is another `minecraft:custom_data` key declared in
  `component_types`; the screen press path is the one 0.2.18-0.2.20 proved;
  `living_release_using_item` (`horizon-mod-vocab/src/host/living.rs:681`,
  server, WorldOnly) is the stop; `ctl state` reports `using`. Verdict:
  **expressible**, no blocked symbol.

### What landed (0.2.21)

- `mininggadgets:precision` in the gadget's `minecraft:custom_data` (a byte,
  absent = off), registered in `component_types`. `read_precision` /
  `write_precision` (off removes the key, as `write_range` does).
- Pure rules: `SETTINGS_PRECISION_RECT` `[140, 74, 72, 12]` right of the
  squares, `SettingsPress::Precision`, the `precision` payload round trip,
  `settings_precision_label` ("Precision: on/off") and `precision_stops`
  (precision and a plane fired).
- The screen: the button draws bright while on, a press flips the local copy
  and queues the press; the server reads the stored flag, toggles it and
  writes only that component.
- The held-use rule: after a pulse's plane (or a countdown's) fires with
  precision on, `stop_precision_use` calls `living.release_using_item`
  (upstream's `stopUsingItem`) and re-marks the repeat guard, so the held key's
  repeats do not start a fresh pulse (upstream's `canMine = false`).
- `/mininggadgets info` gained `precision on|off` before `t=`.
- Deviation: the port's press pulse breaks the plane at once (the long-recorded
  one-pulse-per-click model), so precision ends the use right after that plane
  rather than after a per-block countdown; the net rule (one plane per press
  while on) is upstream's.

### TDD and ladder (hosted)

Red **51000546931** (GitHub, `ubuntu-24.04`, branch head `9db21ed`): fmt
`EXIT:0`, unit `test result: FAILED. 99 passed; 6 failed` `EXIT:101` - exactly
the six new tests
(`gadget::tests::the_precision_flag_round_trips_and_defaults_to_off`,
`runtime::tests::a_fired_plane_stops_the_held_use_only_with_precision`,
`runtime::tests::precision_payload_round_trips`,
`runtime::tests::precision_label_names_the_flag`,
`runtime::tests::precision_press_is_the_precision_rect`,
`runtime::tests::settings_precision_press_changes_neither_range_nor_upgrades`),
the stubs `not yet implemented` (the rect test on its missing branch); the e2e
job was skipped by the `needs: ladder` gate. An earlier red push 50997572189
was discarded at fmt (five rustfmt hunks); its hunks were applied.

Green **51001594507** (Sengi, `ROUTE_DECISION backend=sengi kind=full
runner_label=sengi-basic-4-ubuntu-2404`): fmt `EXIT:0`, unit `test result: ok.
105 passed; 0 failed` `EXIT:0`, clippy `EXIT:0` (0 warnings), package x2
`BUILD_CMP=identical`, `check` `EXIT:0`, `fits` `EXIT:0` (`7ec3f5b made for`),
e2e default `PASS` + `EXIT:0`, inverted SELFTEST leg `EXIT:1`.

### In-game proof (run 51001594507, phase 1 first then 0, Z, Y, S, R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log`:

- `precision off: near plane 0 stone, far plane 0 stone` then buffer `6400 FE`
  (the control: the hold mined both 3 x 3 planes, 1,800 FE each)
- `precision press click-at 176,80: {"ok":true,"screen":"mod"}`
- `info after the precision press: Mining Gadget: 10000/1000000 FE, per block
  200, range 3 of 3, upgrades size_1, beam 5, mode auto, precision on, t=376`
- `precision on: near plane 0 stone, far centre 'minecraft:stone', using null`
- buffer after it: `8200 FE` (exactly the near plane's 1,800)

The only flag writers are the two Precision presses (no command exists); the
other controls read unchanged (`range 3 of 3, beam 5, mode auto`) across the
press, and the restore press reads `precision off` again.

SELFTEST leg (`e2e-selftest-1.log`) **FAIL + `EXIT:1`** at 1:
`FAIL: the far plane is 'minecraft:stone' after the precision hold, expected
the inverted air`.

Visual: screenshots read-open 15 frame(s), sha256 bc6798ac1e1ff04c6fac165772c5efaa4136b18dc03bf1e89ec25ed422618451, 5b50fa7ac496728971518d1c4c0088733adc385b9ffd0241cac6cc92f5c771e0, f7f0e45208bb69cb10052bea04336eab3167356278d129c4462d73f3c4136810, 8d75c037795cc7bba0a5a53fe4472d6226467ea791b85c27ef49e84da3d2bf0b, 6b201a4f9b11bd4ce8d30c580280375b00f1b4d75047c1f6df56fa4baeec2cdd, 6b0e60076190db658978809312b1d46cbc9a320c93a6c586b04cb419fd23a6cc, 435a74d4e6db9ba355192935de3d80306f4056a0b3e084f41992d27da706f32b, 2566acced663f2d22512168f40d0d2419fd3299eddcabb0a9ecc14a7d7f783e6, e2268cf8bd07eacdf6f96f19dd23fb63aa618d597346f20c5f80f586738fa376, 663ca699a9b297fd70abfce553c967c06c66617b8145c53a8d1575b974c8e384, 82737c4bb2ade4d299c53c859c2a76813e1aac928f0b67267b49051d325e5bdd, 26366cb4cbaf600622bf7ff3781697d989dd1cfa6eaf3ec4fd0dc6ae9f7b0273, f8990df1eee769c81de5f7c9ea81afe2ee36e720b4fc6f0dcde0618228839de2, d6e8fef807a9d11efd3c990acc4b6db1451f7ca3ec25f55e79588030ec6b651f, c09343f5589c41a9b62dd0c01fb3876246d9e88b789f06badc5ebfccd9a1cb3f, verdict recorded (precision: "Precision: on" bright on the panel with Size 3 x 3, Mode Automatic, Beam range 5 of 10; standalonesettings/beamrange/sizemode: "Precision: off"; the table screens, ghost and beam frames agree with their parsed states/censuses/differentials), PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404); single backend: no other backend tried

Coverage: the precision component codec `tested` (unit: default absent,
byte 0, non-byte, removal); the press rect/payload/apply and the stop rule
`tested` (unit); the screen write `tested` in game (1: off -> on -> off, info
readback, no command); the held-use stop `tested` in game (far plane intact,
using null, buffer exactly one plane) with the precision-off control mining
both planes; every earlier coverage row stands re-proven by the same run's
later phases.

### Package

0.2.21, **201555 B**, sha256
`480218273b66f846d44e4bc9596108d6b9a778944ad1c3918f8a9230304ee3de`, 183 files;
built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits`
`EXIT:0`, deployed by `gh-slice.sh mirror` to
`ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.21

The gadget's settings screen now has a Precision control. Press it and the flag
is written to the gadget; while it is on, one press mines one plane and the held
use ends, instead of the button continuing into the plane behind it. Proved in
game on the hosted pipeline: with two 3 x 3 stone planes aimed at, precision off
mined both for 3,600 FE, precision on mined only the near one (far centre read
back stone, `ctl state` using null, buffer exactly 1,800 FE), the info line read
the flag with no command sent, the press moved no other control, and SELFTEST
failed on the inverted far-plane expectation naming the observed block.
Package: 183 files, 201555 B, sha256
480218273b66f846d44e4bc9596108d6b9a778944ad1c3918f8a9230304ee3de.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Block-click beam clipping (0.2.22, 2026-12-22)

The 0.2.19 deviation is fixed: a direct block click now fires only through the
beam-clipped looking-at ray, as upstream's use tick does, instead of bypassing
it with the game's block-reach hit. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/blockclick/gate.log` (written before any
edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.19, no open `submit/mininggadgets-*` PR; the queued 0.2.19/0.2.20/0.2.21
snapshots were not touched; next unused version 0.2.22.

### Gate (re-derived at v1.18.8, exact symbols)

- Upstream (public repo `Direwolf20-MC/MiningGadgets`, HEAD
  `37b5fcc8f8615e216944f6ebdd6ba3ff4bfe4481`, clone read in place and deleted
  after the gate log): `MiningGadget.java:226-262` `use` only starts the held
  use; `:422-427` `onUseTick` reads `MiningProperties.getBeamRange(stack)`,
  ray-casts `VectorHelper.getLookingAt(player, Fluid.NONE, range)` and collects
  the plane from that `lookingAt`; `VectorHelper.getLookingAt` clips
  eye -> eye + look * range (COLLIDER, fluids none). A block click and an air
  click enter the same use, so every route is clipped.
- Pin surface: `EntityRef::pick(host, distance)` is the ray equivalent; the
  port already uses it in `dig_tick` and `use_in_air`.
- Verdict: **expressible**, no blocked symbol.

### What landed (0.2.22)

- Pure rule `runtime::beam_click_target(clicked, beam_hit)`: the clipped ray's
  hit, only when it lands on the clicked block.
- `right_click` (the block-click route) now picks with the held stack's beam
  range and fires at that hit; the click is still claimed (cancelled) exactly
  as before, and with precision on the use is only stopped when a plane fired.
- Recorded deviation: upstream mines whatever the clipped ray hits; the port
  refuses when the ray is a different block, so it never mines a block the
  player did not click.

### TDD and ladder (hosted)

Red **51008372547** (Sengi, branch head `4062556`): fmt `EXIT:0`, unit
`test result: FAILED. 105 passed; 1 failed` `EXIT:101` - exactly
`runtime::tests::a_block_click_fires_only_at_the_block_the_beam_reaches`,
`not yet implemented`; the e2e job skipped by the `needs: ladder` gate.

Green **51009300080** (Sengi, `ROUTE_DECISION backend=sengi kind=full
runner_label=sengi-basic-4-ubuntu-2404`, branch head `dbdd6f5`): fmt `EXIT:0`,
unit `test result: ok. 106 passed; 0 failed` `EXIT:0`, clippy `EXIT:0`
(0 warnings), package x2 `BUILD_CMP=identical`, `check` `EXIT:0`, `fits`
`EXIT:0` (`7ec3f5b made for`), e2e default `PASS` + `EXIT:0`, inverted SELFTEST
leg `EXIT:1`.

### In-game proof (run 51009300080, phase 2 first then 1, 0, Z, Y, S, R, P, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log` (the stone two blocks out is inside block reach at
every beam):

- `info after the left-end drag: Mining Gadget: 9800/1000000 FE, per block 200, range 1 of 1, upgrades empty, beam 1, mode auto, precision off, t=318`
- the no-drag control (beam 5): the clicked stone broke, `buffer: 9800 FE`
- clipped click at the same stone with beam 1: `clipped click: block 'minecraft:stone', buffer 9800 FE`
- drag back to the right end, the same click breaks it: `buffer: 9600 FE`

SELFTEST leg (`e2e-selftest-1.log`) **FAIL + `EXIT:1`** at 2:
`block-click clipping: block 'minecraft:stone' with buffer 9800 FE, expected the inverted air (the beam did not clip the click)`.

Visual: screenshots read-open 16 frame(s), sha256 5feb506c0223126c9aa651453e456fcbd1fbf65dd07a9a600bb435e87d9206de, a266078bcc57f9dddea9495346385c5e2b786a69dd6f59c6d7d21dfa82f86248, 2075c5f2e479b79e66e05a77d03b39a668dd8d88577cb93a101c5aa910f70d17, 24c8c1fe4a821b742e6fb6cd897b901bea50786ddf57181bd7d0bba3e124883f, dbaeada14cb787b413be3386e6eddebb8288fb168e6903382832f87c701d89fa, 4973a132bcb45e78f855d47f117c906598dd24ab5112a7fff14c4467bbd5ae55, 82b116c539def754a556f499a68a46e7725ac0ca095a944c8c9120ad632e730e, 2c6d02cd69e7d34fa82498208c1282db0ecc92fb17f11dd496be3e789ef1b329, 7c672f6fe3ee6d5703a7b21339412f2875971bee54bf9c24c96c283a90589be7, 479cc3bb94fcf1ff2991e563069f48166f9d0a9b52146842a2e3ff1c084af783, 7ad59bc92ac6a5eb430c42230210bb9ac314f8f7c06033de24607fdfb3995a44, 6b5b08e58cccfaced626221fd29226c3a0a889c6a2764fd459a62eff748b96a4, 1d8bec5751b7257856cebce19924b1195fa023df3f3dbf4942b65f35d3ae0d75, 95933ae44453ac26854858f52db6c0791c5bd869e2a0d22769cffff852a20495, 526d83785378050fb033844fdfac11697e35916a14c3da6d49191bfbe933e957, 029dc7675b197e95358110e6a52aa2d319df721395e3493453e7c5d3b90764d6, verdict recorded (blockclick: the settings panel reads "Beam range: 1 of 5" with the 9800 FE info line after the left-end drag and the stone standing; the 15 older frames agree with their parsed states/censuses/differentials - see `shots-51009300080/visual-verdict.txt`), PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404); single backend: no other backend tried

Coverage: the clipping rule `tested` (unit: same block, a different block on the ray, a miss); the block-click route's beam clip `tested` in game (2: the default-beam control broke the stone at 200 FE, the beam-1 click left it and the buffer, the restored beam broke it at 200 FE); the inverted expectation is a counterfactual (`SELFTEST=1` `EXIT:1` naming block and buffer). Every earlier coverage row stands re-proven by the same run's later phases.

### Package

0.2.22, **202247 B**, sha256
`d9f85028602a70c411ebffeb5879f4c0f7db2e6ef7b88e61e95b21f2c86dc41d`, 183 files;
built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits`
`EXIT:0`, deployed by `gh-slice.sh mirror` to `ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.22

The laser now respects the beam's length on every route. Clicking a block directly
used to fire at it even when the beam-range slider had shortened the beam below
the block's distance; now the block click is clipped to the beam exactly like the
air ray and the held tick, so a block beyond the beam is never mined and never
charged. Proved in game on the hosted pipeline: with the block two blocks out and
the beam dragged to 1, the click left the stone and the buffer untouched at 9800
FE, while the same click at the default beam broke it for 200 FE and the restored
beam broke it again; the info line read the beam with no beam command sent, and
SELFTEST failed on the inverted clipped-click expectation naming the observed
block and buffer. Package: 183 files, 202247 B, sha256
d9f85028602a70c411ebffeb5879f4c0f7db2e6ef7b88e61e95b21f2c86dc41d.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Modification Table per-card Extract selection (0.2.23, 2026-12-22)

Deviation item 4's last piece: the table screen now lists the installed upgrade
cards, a click selects one, and Extract takes the selected card by its exact
name - the no-selection press keeps the old most-recent behaviour. Brief
`var/migration/brief-slice-mininggadgets-topup.md`, report
`var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/extractselect/gate.log` (written before any
edit). Pin Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.19, no open `submit/mininggadgets-*` PR; the queued 0.2.19/0.2.20/0.2.21/
0.2.22 snapshots and changelogs are pending publication elsewhere and were not
touched; next unused version 0.2.23.

### Gate (re-derived, exact symbols)

- Jar census (`mininggadgets-1.18.8.jar`, SHA-1 `2f97c2d5...ad30`):
  `client/screens/ModificationTableScreen.class` (+ `$ScrollingUpgrades`),
  `common/network/data/ExtractUpgradePayload.class`,
  `common/network/handler/PacketExtractUpgrade.class`; lang
  `mininggadgets.text.empty_table_helper`: "Shift click to insert from your
  slots or drop upgrade onto this screen. Click upgrade to remove."
- Upstream (recorded in the 0.2.10 gate): the screen draws installed card
  icons and a click sends `ExtractUpgradePayload(tePos, name)`
  (`ModificationTableScreen.java:145-174`); `PacketExtractUpgrade.java:21-30`
  calls `extractButton`; `ModificationTableCommands.java:77-112` removes the
  exact name and gives the card back.
- Pin surface: `BlockEntityPart::screen_click` (`ScreenClickEvent.at`, the same
  panel point the button row already maps) returns the menu button id the
  server's `menu_button` receives; the BE data slots are the draw's only state.
  Verdict: **expressible**, no blocked symbol.

### What landed (0.2.23)

- `src/runtime.rs`: `CARD_SLOTS` (12 squares fit the row),
  `CARD_COUNT_SLOT` (data slot 10), `upgrade_card_count` (menu data to count),
  `card_rect`/`card_at` (row hit-test), `EXTRACT_CARD_BASE` (100),
  `extract_button_id`/`extract_card_index` (the Extract press carries the
  selection), `extract_target_at` (selected exact name, else most recent;
  a stale selection falls back).
- `src/table.rs`: `SELECTED_CARD` (client-side, cleared by the Extract press);
  the tick sync writes the installed count into `data[10]`; the screen draws
  one numbered square per card (selected bright) and maps presses on them to
  the selection; `extract_pressed` takes the selected index; `menu_button`
  routes `EXTRACT_CARD_BASE + i` ids.
- Content fix (root cause of the first failed e2e): the table menu type
  declared `{"slots": 31}` with **no `data_slots`**, so the engine sent the
  client zero data slots and the card row could never draw or hit-test
  (`lan/containers.rs` resizes the menu data to the declared count). It now
  declares `{"slots": 31, "data_slots": 11}` (assemble script updated too);
  the toggle-square shading rides the same vector and starts working for real.
- Deviations: upstream extracts on the card click itself; this screen selects
  then Extract (the dispatch's shape). The squares are numbered, not item
  icons, because `screen_draw` receives only i32 data slots, never the gadget
  stack. Selection is client-side until the press, like the settings screen's.

### TDD and ladder (hosted)

Red **51016487036** (GitHub, `ubuntu-24.04`, branch head `0a7ac4f`): fmt
`EXIT:0`, unit `test result: FAILED. 105 passed; 3 failed` `EXIT:101` - exactly
`the_card_row_maps_points_to_drawn_cards`,
`the_extract_button_id_carries_the_selected_card` and
`the_extract_button_targets_the_most_recent_upgrade`, `not yet implemented`;
e2e skipped by the `needs: ladder` gate. Discarded fmt reds before it:
51015685626 (Sengi) and 51019438747 (GitHub), their rustfmt hunks applied.

In-game red (the defect the first e2e found): **51020976890** (GitHub) - ladder
green 109 tests, e2e `FAIL: card extract selection: extracted 'magnet',
expected fortune_1 (the selected card)`, `EXIT:1`; its frame showed the card
row absent and every toggle square dark (data never reached the client).
Second red for the data-slot rule, **51026680886** (GitHub): `test result:
FAILED. 108 passed; 1 failed` `EXIT:101` - exactly
`the_menu_data_names_the_installed_card_count`.

Green **51028989851** (GitHub): fmt `EXIT:0`, unit `test result: ok. 109
passed; 0 failed` `EXIT:0`, clippy `EXIT:0`, package x2
`BUILD_CMP=identical`, `check` `EXIT:0`, `fits` `EXIT:0` (`7ec3f5b made for`),
e2e default `PASS` + `EXIT:0`, inverted SELFTEST leg `EXIT:1`. Final green
**51035569542** (GitHub, `ROUTE_DECISION backend=github kind=full
run=51035569542 runner_label=ubuntu-24.04`) adds the card row moved above the
button row (the first frame showed it overlapping the Inventory label) and the
`SELFTEST=T` family leg: same ladder lines, package x2 `BUILD_CMP=identical`,
`check`/`fits` `EXIT:0`, e2e default `PASS` + `EXIT:0`, family SELFTEST `EXIT:1`.

### In-game proof (run 51035569542, phase T then N, M, L, K, J, I, A-H, and the family SELFTEST leg)

Quoted from `e2e-human.log`:

- `shift-click mininggadgets:upgrade_fortune_1 slot 5: {"ok":true}` then
  `shift-click mininggadgets:upgrade_magnet slot 6: {"ok":true}`
- `fortune card click-at 139,119: {"ok":true,"screen":"container"}`
- `extract button click-at 213,135: {"ok":true,"screen":"container"}`
- `after card extract: fortune 1, magnet 0, slot300 still mininggadgets:mininggadget`
- `info after the selected extract: Mining Gadget: 10000/1000000 FE, per block
  225, range 1 of 1, upgrades magnet, beam 5, mode auto, precision off, t=4398`
- `no-selection extract: magnet back` and `info after the no-selection extract:
  Mining Gadget: 10000/1000000 FE, per block 200, range 1 of 1, upgrades empty,
  beam 5, mode auto, precision off, t=4465`

The only presses in the leg are screen clicks (no extract command); the magnet
card was inserted after fortune_1, so the selected extract taking fortune_1 is
the per-card selection, and the following press taking magnet is the
most-recent control.

SELFTEST family leg (`SELFTEST=T`, `e2e-selftest-1.log`) **FAIL + `EXIT:1`** at
T: `(selftest: must fail) asserting the extract did NOT take the selected
fortune_1` / `FAIL: card extract selection: extracted 'fortune_1', expected
magnet (selftest inversion; the selected card really came out)`. The generic
`SELFTEST=1` leg still fails first at phase 2 (block-click clipping), so the
family name runs this inversion on its own.

Visual: screenshots read-open 16 frame(s), sha256 090d0175fc0cf4bc884ed0bab65e57b42e0bbc49149ec0e3436f5d3ddff93679, 2d231416a23a60a7a7a46b067d854f3f10d4536a2eb1248fc1f3b3836d94f8ec, 32a5a51a903870e8be911a3c27203e4c2626a68d8b36dd700513bc68aa940519, 0101ccaf85befb9bbd6aa30e72acf3b9b865ff8e3bf828ad67801392ea241feb, 60dac298deb8933ba837c9319989388dfc7686b53c8bfd29740acfa3f936a0a8, b0033862a02bf68bbce29c816e9927e2e9a2a7bb902cd64cba7f3f19367f72dd, d3551203a9ba0d01e7e162bb47003280146d35f52201c141640ac3eef5249ce7, 1a89338acfeac57a6885b5891832431b3f9f32cdab70578a6d4ebcbdac05b355, a8fb5f50fd0f95398409441ee18775addb9ed47bf64616d36b12cd317d1268a9, 16db05b9aebcf0728619181278ddae80c6a88894f316345e520c96d3fae8e681, 62a3bab52a0ad1d0fb4307dcf0be5573fa75e65e73983463d6a78e54763299b5, e36b291e9b9c8ac20cbd39e46cf709f716eb6704a4d31b0fec0faa1f896b6915, 0090dc4ad4dc58e7170a6ff27546143b447a5f83baaf1e592464a5496d3d3602, 30de9e6a9e8db10f775264a99ff83d774cd61a76fe49a7fb28d528ce2f3109fa, d25425bb73814be88c6a643e4e97e2d23bf4f8cc8c97d7b1d2bef2ac4027f62f, f51e243b4bdac7785dc0be2dee5047f8ab6e26acdfaeeaf8a77ff112bc90e1fa, verdict recorded (modtablemenu now shows the card row above the buttons: square 1 selected bright, square 2 grey, the fortune_1 toggle square lit, with no overlap of the Inventory label; settings/filterscreen show their established table states with the card row tracking the installed list; beamrange/precision/sizemode/standalonesettings/blockclick agree with their parsed readbacks; beam vs beamcontrol and the ghost/plane/orphan frames agree with their pixel differentials and censuses), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=51035569542 runner_label=ubuntu-24.04); single backend: no other backend tried

Coverage: card row draw/hit-test `tested` (unit tables + the in-game press); selected extract `tested` in game (fortune_1 out while the more recent magnet stayed, info lists magnet, SELFTEST family inversion); no-selection control `tested` in game (magnet out); stale selection fallback `tested` (unit); menu data declaration `tested` (the failed run's absent row, then the drawn row and `upgrade_card_count` unit); item-icon cards `not ported` (no item access in the draw - numbered squares instead); upstream click-to-extract `not ported` (select + Extract is the stated deviation). Every earlier coverage row stands re-proven by the same run's later phases.

### Package

0.2.23, **204151 B**, sha256
`f24c22b200382bc7dd36d21e707e7fae3da37c6ddd079a09ff24190fe558317f`, 183
files; built twice byte-identical on the runner (`BUILD_CMP=identical`),
`check`/`fits` `EXIT:0`, deployed by `gh-slice.sh mirror` to
`ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.23

The Modification Table screen now lets you pick which upgrade leaves the gadget.
Its installed upgrade cards stand in a row above the buttons, each one numbered;
click a card to select it (bright) and press Extract to take exactly that card
out, or press Extract with nothing selected to take the most recent one as
before. The gadget keeps everything else, its price and range following the
shortened list. A menu-data fix makes the screen state actually reach the client:
the card row and the upgrade toggle squares now shade from the real installed
list. Proved in game on the hosted pipeline: with fortune_1 installed first and
magnet second, selecting the fortune card and pressing Extract returned
fortune_1 while magnet stayed installed (info reads upgrades magnet at 225 FE),
the next press returned magnet, a frame shows the row with the first card
selected, and the family SELFTEST inversion failed naming the observed card.
Package: 183 files, 204151 B, sha256
f24c22b200382bc7dd36d21e707e7fae3da37c6ddd079a09ff24190fe558317f.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The standalone settings screen's remaining controls, next the visuals menu and
the volume/freeze-delay sliders (deviation item 3 remainder: no port components
exist for them yet). Gate first whether the mod screen can host them at this pin
(the 0.2.19 slider route already proves press/drag/release with the mouse
point), then bind each to a component read by the behaviour it changes - the
freeze delay to the ghost idle sweep's constant, the volume to the (unported)
laser sound loop, which the clienthalf gate deferred as unprovable without
audio. Concrete assertion if expressible: drag the freeze-delay slider and the
ghost's regrow after release waits the new tick count (read by the mid-hold
or post-release census timing) with no command sent; the no-drag control keeps
10; `SELFTEST=1` inverts the expected wait and must FAIL EXIT:1 naming the
observed tick count. If the visuals menu has no behaviour behind it at this
pin, close it as `blocked(<symbol>)` with the gate evidence instead.

## Freeze-delay slider (0.2.24, 2026-12-23)

The standalone settings screen's second slider landed: its track sits under the
toggle squares, a press starts a drag, the release writes the gadget's new
`mininggadgets:freeze_delay` component, and the ghost idle sweep reads it per
ghost (the timeout captured when the gadget last touched the ghost). Ten ticks
is the default regrow; a slider value of N (1..10) makes an untouched ghost
regrow after N ticks. Brief `var/migration/brief-slice-mininggadgets-topup.md`,
report `var/migration/slice-mininggadgets-topup.md`. Gate evidence:
`ports/_shared/evidence/mininggadgets/freezedelay/gate.log` (re-derived by the
successor session: the predecessor wrote no gate log before its edits). Pin
Horizon `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, game 26.3.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.23, no open `submit/mininggadgets-*` PR; 0.2.24 is unused. The port was
re-cut to c666da0 before this slice (`repin-port.sh mininggadgets --check` exit
0: horizon and mixins current, `.horizon/sdk` current).

### Gate (re-derived, exact symbols)

- Jar census (`mininggadgets-1.18.8.jar`, SHA-1 `2f97c2d5...ad30`):
  `client/screens/MiningSettingScreen.class` (+ its inner classes),
  `setup/MGDataComponents.class`, `common/items/gadget/MiningProperties.class`;
  lang `tooltip.screen.freeze_delay` "Freeze Delay", `delay_explain` "Controls
  how often a freeze particle is spawned ...", `tooltip.screen.volume`,
  `tooltip.screen.visual_settings`, `tooltip.screen.visuals_menu`.
- Upstream's freeze delay throttles freeze particles (the lang text above).
  This port has no freeze particles (client half unported), so the delay drives
  the ghost idle sweep instead - the binding the previous slice's next-slice
  proposal named, recorded as a deviation.
- The slider surface is the one 0.2.19 proved at this screen
  (`screen_mouse_button_pressed_pre`, `_dragged_pre`, `_released_pre` carrying
  `ScreenView.mouse` in GUI pixels; the harness drives `ctl drag-at`), and it
  still compiles and runs at c666da0 (this slice's green run).
- Verdict: **expressible**, no blocked symbol.

### What landed (0.2.24)

- Component `mininggadgets:freeze_delay` (int, absent = 0) in the gadget's
  `minecraft:custom_data`, registered in `component_types`; `read_freeze_delay`
  clamps 0..=10, `write_freeze_delay` removes the key at 0.
- Pure rules: `SETTINGS_FREEZE_SLIDER` `[16, 92, 120, 10]`, `FREEZE_DELAY_MIN`
  / `FREEZE_DELAY_MAX`, `GHOST_IDLE_DEFAULT` (10), `ghost_idle_ticks` (0 and
  out-of-range read the default, else the slider's ticks), `freeze_from_slider`
  / `freeze_slider_x` / `freeze_press_at`, `SettingsPress::Freeze(i32)` and the
  `freeze:<n>` payload round trip; `settings_apply` leaves range and upgrades
  untouched.
- The screen draws the freeze track, its knob and the "Freeze: N" readout under
  the squares (the old hint line is replaced by the readout, which sat on the
  same row). A press starts a drag (`DRAG_BEAM`/`DRAG_FREEZE`), the dragged
  handler follows the pointer, the release sends the value on the settings
  channel, and the server clamps it into the component.
- The sweep: every standing ghost carries the idle timeout of the gadget that
  last touched it (`ghost_place(..., idle)`), and `sweep_ghosts` regrows it
  after that many untouched server ticks; the fixed `GHOST_IDLE_TICKS` is gone.
- c666da0 re-cut adaptations the compile required (none was the slice's own
  feature): `ModContainer.facing` (`Some("facing")`, the barrel template's
  property), `Screen.slots` as `Vec<Option<ScreenSlot>>`, and the strict
  `&i32` tag read in the new codec.

### TDD and ladder (hosted, c666da0)

Red **51354355113** (Sengi): fmt `EXIT:0`, unit
`test result: FAILED. 109 passed; 4 failed` `EXIT:101` - exactly
`gadget::tests::the_freeze_delay_round_trips_and_clamps_to_the_sliders_range`,
`runtime::tests::ghost_idle_keeps_the_ten_tick_default_without_a_delay`,
`runtime::tests::settings_freeze_payload_round_trips` and
`runtime::tests::settings_freeze_press_changes_neither_range_nor_upgrades`;
e2e skipped by the `needs: ladder` gate. Earlier ladder reds on the way, kept in
this record: 51349065751 and 51350568816 (fmt: the predecessor's dirty hunks),
51352753683 (the first c666da0 compile: the three re-cut breaks above). In-game
reds after a green ladder: 51355526063 (`ctl wait` refused while the hold task
ran - the harness now stops it first), 51360206941 and 51364351405 (the second
leg's aim occluded by the first leg's plane; the leg now clears its walls and
retries the census).

Green **51370487343** (GitHub, ubuntu-24.04, push twin of the prepared head):
fmt `EXIT:0`, unit `test result: ok. 113 passed; 0 failed` `EXIT:0`, clippy
`EXIT:0` (0 warnings), package x2 `BUILD_CMP=identical`, `check` `EXIT:0`,
`fits` `EXIT:0`, e2e default `PASS` + `EXIT:0`, the inverted SELFTEST leg
`EXIT:1` (the generic value fails first at phase 2, before P2; the P2
assertion's own counterfactual is the control-vs-dragged differential below).

### In-game proof (run 51370487343, phase P2 inside the full scenario)

The 3 x 3 deepslate plane ghosts behind a wool wall under Mining Fatigue, the
held gadget is replaced by a stick and the hold stopped, so the use ends
without the mod's release hook and the ghosts stand for the sweep:

- no-drag control: `mid-hold plane census at x=203: 9 ghost(s)`,
  `abandoned ghost regrew after 9 tick(s) (5 poll(s), 0 cell(s) left)`;
- drag `drag-at 130,97 -> 40,97: {"ok":true,"screen":"mod"}`, then
  `mid-hold plane census at x=205: 9 ghost(s)`,
  `abandoned ghost regrew after 4 tick(s) (1 poll(s), 0 cell(s) left)`;
- differential 5 ticks (asserted at least 3), no freeze command sent - the
  only writer is the slider's payload.

Visual: screenshots read-open 19 frame(s), sha256 fc0bf71bcc33094745c705fcae8b808463121a81bbc859388365eae3d08bbdd5, f3418fc16dd1efcd5f394ebd9beeb30e166e1877c4a2072f88be9496f329a90b, b9be0adf112bed671679b389f24555835795a541d505f2e7e29ebbbf1ad579db, dd3468ac33c4b436ea767fe5903fd5a584ee502e888c3a0c20861e710b90ce1d, f053e628028e5fbe1de61064f3525be2315def4603fb0480a1bb4f3f85e73e8d, 25142da416ac35be379c404083cd1e3db0122b025275e97da0ae8164649b025e, 81c9e0d399e8acb5a0638b959082862b517116af5f5b0146880a48346c471147, 643ea4f5d8e85b417b9c5eb7dece2f0536ed50a5fd7b6a590d9672d7d2ccb90d, e75c32e93258e8380e617faedc5005d7dc7702350c85e13cefb2d88ec18b398d, 3dc7b9cb66a7d5a3e6b1ef1df6f41cd020616d529611ef24d0013de35b6b1afc, 2047f33536739e5154016f054c70aecd8e225667d1e6e894e371c00ff1173db4, 398681f2f4e7d4c7746d02906feae424bdf749fe20cf713a56ed23a8c6bc23da, 7136f138200845443cd6e5d9ff13aff54459ea0dba3a2af0e4a42cec8fc16cf9, 5ca47f96bdbd28fc2911b990389eb07c6fb2d052b06b19f11ef6accdf50bc4df, 529e10b9b0dc2a5ab85bdd1891b7cd1b146baa7776e13be0090f2bdb6b2d4e1c, 8860a69d67066e9e4dcce6e1c9dacab10f11480fdc04afda1215669b4406c817, b276beb7b34246fe66e318109a5a51646fec14a17a4fead4b8d50ddb8fd3b811, aef407586b13dcef277f7c4f9f456531457670d9372de90204cc7c1b1ccd72db, be4ce795fec3dea8e9e5339757ca9260d4621e9a9bb6204117b91a427fe80c8c, verdict recorded (freezectl/freezedrag: the 3x3 ghost plane stands mid-hold on both planes; freezeslider: knob at the 2-step with "Freeze: 2"; the other frames agree with their parsed readbacks and pixel differentials; see shots-51370487343/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 51370487343 is the push twin of the prepared head); single backend: no other backend tried

Coverage: freeze slider mapping/knob/press `tested` (unit tables); the
component codec `tested` (unit: default absent, round trip, clamp both ends,
default removes); the drag press/drag/release and the server write `tested` in
game (the sweep wait changed from 9 to 4 ticks after the drag, no command
sent); the per-ghost idle capture `tested` in game (two planes, two legs); the
no-drag control `tested` in game (9 ticks, the ten-tick default); the visuals
menu and the volume slider `not ported` (no port component yet; volume needs
the unported sound loop); freeze particles remain `not ported` (client half).
Every earlier coverage row stands re-proven by the same run's later phases.

### Package

0.2.24, **206652 B**, sha256
`8544ee77b60586f8d8a1dbd144683e9c07013cf5fdc43498b1b1d2e6077253e8`, 183
files; built twice byte-identical on the runner (`BUILD_CMP=identical`),
`check`/`fits` `EXIT:0`, deployed by `gh-slice.sh mirror` to
`ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.24

The settings screen gains its freeze-delay slider: drag it under the upgrade
squares and the ghost's idle regrow follows - a ghost no gadget touches any
more waits the slider's ticks (ten by default) before the original block comes
back. The value is stored on the gadget itself as its freeze-delay component,
the screen reads it back ("Freeze: N"), and the slider applies on release.
Also re-cut to Horizon c666da0 + mixins 4b21053b (launcher 0.2.114): the table's
container declaration names its facing property and its screen slots use the
pin's `ScreenSlot` type. Proved in game on the hosted pipeline: an abandoned
plane ghost regrew after 9 ticks with no drag and after 4 ticks with the slider
at 2, no command sent. Package: 183 files, 206652 B, sha256
8544ee77b60586f8d8a1dbd144683e9c07013cf5fdc43498b1b1d2e6077253e8.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The settings screen's remaining controls: the volume slider and the visuals
menu (the last of deviation item 3's settings controls). Volume drives the
laser sound loop, which this port does not carry, so gate first whether the pin
has a mod-sound play surface and whether `ctl audio record` captures it as
non-silent samples; if not, close it `blocked(no-sound-surface)` with the gate
evidence. The visuals menu's jar keys (`visual_settings`, `visuals_menu`) must
be gated against the screen's actual behaviour - if it only edits the beam
colours the draw already fixes, close it blocked too. Concrete assertion if
expressible: drag the volume slider to its left end, fire a shot and record the
game mix with `ctl audio record start` - the WAV peak is zero at 0 volume and
non-zero at full, with the no-drag control at the default; `SELFTEST=1` inverts
the expected peak and must FAIL EXIT:1 naming the observed peak.

## Visuals menu + volume slider gate (0.2.25, 2026-12-24, ee172b7)

The settings screen's visuals page landed (the last implementable control of
deviation item 3), and the volume slider is closed `blocked(no-audio-capture)`
with gate evidence. Brief `var/migration/brief-slice-mininggadgets-next.md`,
report `var/migration/slice-mininggadgets-topup.md` (the `0.2.25` section).
Gate evidence: `ports/_shared/evidence/mininggadgets/visuals-ee172b7/gate.log`
(written before any edit/re-cut; the predecessor's c666da0 gate is
`ports/_shared/evidence/mininggadgets/visuals-c666da0/gate.log`). Pin Horizon
`ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1.

Registry at the gate: GitHub mirror `horizon-rust/horizon-mods` main newest
0.2.24 (the delivered bytes, sha `8544ee77...`), no open `submit/mininggadgets-*`
PR; GitLab project 89912220 main 0.2.1, no open MR; 0.2.25 unused. The
predecessor bumped the manifest/Cargo 0.2.24 -> 0.2.25 for this slice, so the
ee172b7 re-cut ran `--bump none` (no double bump; 0.2.26 not created).

### Gate (re-derived at ee172b7, exact symbols)

- Sound surface: `ClientHost::play_local_sound(&SoundPlay, after_ticks) ->
  Option<SoundRef>` is present at ee172b7
  (`crates/horizon-mod-vocab/generated/mod_api_generated.rs:8160` doc), so a mod
  CAN play a client sound. The **capture** surface refuses without a live output
  device: `crates/horizon-client-render/src/audio.rs:3296` "no audio output
  stream is open: audio capture needs a live output device" and `:3010` "no
  audio output device on the {} host". The harness sets `HORIZON_NO_AUDIO=1`
  (`tools/e2e.sh:216`), a hosted runner has no audio device, and the jar's
  `LaserLoopSound.class` is not carried (`assets/`/`data/` have no sound files).
  In the green run's default leg the probes print the exact replies:
  `audio status: {"capture":{"active":false,...}}` and
  `audio record start: {"error":"no audio output stream is open: audio capture
  needs a live output device"}`. Verdict: volume slider
  **`blocked(no-audio-capture)`** (play surface present, capture absent, sound
  loop unported; the WAV-peak assertion is not expressible on this pipeline).
- Visuals menu: jar census (`mininggadgets-1.18.8.jar`, SHA-1 `2f97c2d5...ad30`)
  has `client/screens/MiningVisualsScreen.class` (+ inner classes) and lang
  `tooltip.screen.visual_settings` "Visual Settings", `visuals_menu` "Edit
  Visuals"; upstream v1.18.8 (`37b5fcc8`) `MiningVisualsScreen` edits the break
  type (`BREAK_TYPE`, Shrink <-> Fade) and six 0..255 sliders (outer R/G/B,
  inner R/G/B, `LASER_COLOR`) with a two-colour preview. At ee172b7 no pin
  symbol blocks binding the colours to the beam draw or the break style to the
  ghost payload/draw. Verdict: **expressible**, implemented.

### What landed (0.2.25)

- Components `mininggadgets:color_outer`, `mininggadgets:color_inner` (packed
  `0xRRGGBB`, absent = 0xFF0000 / 0xFFFFFF) and `mininggadgets:break_type` (int,
  0 shrink / 1 fade, absent = shrink) in the gadget's `minecraft:custom_data`,
  registered in `component_types` (`src/lib.rs`); `read_colours` /
  `write_colours` / `read_break_style` / `write_break_style` in `src/gadget.rs`
  (defaults remove the key).
- Pure rules (`src/runtime.rs`): `SETTINGS_VISUALS_RECT` `[140, 44, 72, 14]`,
  `VISUALS_SLIDERS` (six tracks), `VISUALS_BREAK_RECT`, `VISUALS_BACK_RECT`,
  the two preview rects, `LASER_OUTER_DEFAULT`/`LASER_INNER_DEFAULT`,
  `colour_channel`/`with_colour_channel`/`colour_argb`, `visual_slider`/
  `visual_value`/`visual_with`/`visual_from_slider`/`visual_slider_x`,
  `VisualPress` (`Slider(index, value)`, `BreakType`, `Back`), `visual_press_at`,
  `visual_payload`/`visual_press_from_payload` (`color:<index>:<value>`,
  `breaktype`; Back is client-only), `BreakStyle` + `break_style` /
  `break_style_int` / `break_style_label` / `ghost_scale_styled` /
  `ghost_overlay_dim`; `SettingsPress::Visuals` (`visuals` payload) and the
  `settings_apply` no-op arm; six new unit tests.
- The settings screen (`src/gadget.rs`): a Visuals button opens the second page
  (`SettingsPage::Visuals`); it draws the six colour sliders (track, knob,
  value), the outer/inner preview bars, the Break button and Back; a press on a
  slider starts a drag (`DRAG_COLOR + index`), the drag/release follow the
  pointer and send `color:<index>:<value>` on the settings channel; the Break
  press flips local Shrink/Fade and queues `breaktype`; Back returns to the
  main page. The server's `apply_settings` writes only the edited component.
- Reads: `submit_custom_geometry` draws the beam in the held gadget's stored
  colours (defaults FF0000/FFFFFF) instead of the old constants; the ghost
  payload carries `GhostFade` (the gadget's break style at placement) and the
  ghost draw uses `ghost_scale_styled`/`ghost_overlay_dim` (Fade keeps the
  ghost full-size and dims the overlay; Shrink keeps the stage scale).
- `/mininggadgets info` gained `colors <outer>/<inner>, break <style>` after
  `t=` (the e2e's earlier substring patterns still match).
- ee172b7 re-cut adaptations (not the slice's feature): `Screen.slots` is now
  `Vec<Option<[f32; 2]>>` (`table.rs` menu drops the `ScreenSlot` wrapper);
  `ModContainer` has no `facing` field, so `Hooks::register` calls
  `Registrar::block_container_facing(&block, "facing")`; `mod_api::encode_payload`
  now takes `&T` (`queue_payload` passes `&String`); manifest `[native] game`
  26.3 -> 26.4.1, `horizon` -> ee172b7; `tools/e2e.sh` re-pathed to
  `horizon-ee172b7` / resources `26.4.1`.
- Deviations: the visuals page is a second page of the same mod screen
  (upstream is a separate `MiningVisualsScreen`); colour edits apply on slider
  release (not per drag tick); the Fade style dims the overlay colour instead of
  alpha (the quad colour carries no alpha at this pin); the volume slider is
  `blocked(no-audio-capture)` (above).
- `tools/e2e.sh`: phase Y2 (visuals page: outer-green drag 16,52 -> 86,52 then
  outer-red drag 86,38 -> 16,38 -> `colors 00FF00/FFFFFF`, aimed frame green
  beam pixels >= 20 and red 0, colour restore, Break press -> `break fade`,
  held ghost draw trace `style=Fade scale=1` vs `style=Shrink scale=0.7...`,
  restore); the volume gate probe (`ctl audio status` / `record start`) in the
  default leg; `info()` now reads the newest chat line (newest-first) with a
  fresh-reply retry; `table_take_gadget` deposits the gadget into an empty
  hotbar slot first (so `ctl select` finds it) and waits for `screen playing`.

### TDD and ladder (hosted, ee172b7)

Red (predecessor, c666da0) **51435851013**: fmt `EXIT:0`, unit
`test result: FAILED. 113 passed; 6 failed` `EXIT:101` - exactly the six visuals
stub tests; e2e skipped by `needs: ladder`. On ee172b7 the ladder reds on the
way were: **51610756764** (fmt diffs in the new code, applied),
**51612683428** (compile: `encode_payload` `&T` change; unused import),
**51613845551** (compile: `&String` local), **51615006575** (unit 120 passed,
clippy `unnecessary_get_then_check` in the new test). In-game reds after a
green ladder: **51616017310** (Y2 expected `00FF00` from a pure-red default by
dragging red to 0 alone -> `000000`; harness now raises green to 255 first),
**51621517957** (phase T: the stale oldest-line `info()` readback after the
no-selection extract; `ctl messages` is newest-first), **51625314970** (phase 2:
the `tail -1` newest-first flip read the old line; `info()` now reads the first
match with a freshness retry and `table_take_gadget` deposits into the hotbar),
**51628491155** (Sengi queue-stalled, cancelled, never ran).
Green **51652760108** (GitHub, ubuntu-24.04, head `a976b4f`, workflow_dispatch
via `gh workflow run` after `gh-slice.sh dispatch` kept resolving to the
cancelled run id): fmt `EXIT:0`, unit `test result: ok. 120 passed; 0 failed`
`EXIT:0`, clippy `EXIT:0`, package x2 `BUILD_CMP=identical`, `check` `EXIT:0`,
`fits` `EXIT:0` (`ee172b7  made for`), e2e default `PASS` + `EXIT:0`, inverted
SELFTEST leg `EXIT:1`, SHOT_GATE=PASS frames=21.

### In-game proof (run 51652760108, phase Y2 then S, R, P, P2, Q, X, W, V, U, T, N, M, L, K, J, I, A-H in one run)

Quoted from `e2e-human.log`:
- volume gate: `audio status: {"capture":{"active":false,...}}`,
  `audio record start: {"error":"no audio output stream is open: audio capture needs a live output device"}`;
- `info before the visuals press: ... colors FF0000/FFFFFF, break shrink`;
- `visuals press click-at 176,51: {"ok":true,"screen":"mod"}`;
- `drag-at 16,52 -> 86,52 (outer green): {"ok":true,"screen":"mod"}`,
  `drag-at 86,38 -> 16,38 (outer red): {"ok":true,"screen":"mod"}`;
- `info after the outer-red drag: ... colors 00FF00/FFFFFF, break shrink`;
- `green beam frame 1: beam_pixels=330 frame=1280x720`, `red beam pixels in the same frame: beam_pixels=0`;
- `info after the colour restore: ... colors FF0000/FFFFFF, break shrink`;
- `break-style press click-at 66,87: {"ok":true,"screen":"mod"}`,
  `info after the break-style press: ... break fade`;
- `fade ghost draw trace: [mg-ghost] ... stage=4 style=Fade scale=1 dim=0.73333335 ...`,
  `shrink ghost draw trace: [mg-ghost] ... stage=4 style=Shrink scale=0.7777778 dim=1 ...`;
- `info after the second break-style press: ... break shrink`.
The only writers are the visuals-page presses (no colour or break command
exists). S, R, P, P2, Q, X, W, V, U, T, N, M, L, K, J, I, A-H and the unmodded
control (`items: none`) all stay green in the same run; the SELFTEST leg fails
first at phase 2's clipped-click inversion (`block 'minecraft:stone' with
buffer 9800 FE, expected the inverted air`), EXIT:1.

Visual: screenshots read-open 21 frame(s), sha256 c7af4a7bd777130b535fd511f5820f13df2f9c258980b27f5ebb0355a31d74f2 (visuals), b8ecbbe3511ac6c8931ad87b76af2b699cb8f5f900c1fe79b107ae84742cfdab (beamgreen), e7e384909bcd012b0b00c00aaab6988e8f43e84728868004504b21b0c38769a2 (beam), ff95122369f76b3b4509aed2a6bb9a1248aaf619b1013a26828df12673d22247 (beamcontrol), 6b85380baba52db2993cfc22330132f277db1149c723084885da454820187bcd (standalonesettings), 62f8d85c5d52a7d8385e345dddbad07e0b34b2415daaf1c72e15094ca5a99e3c (beamrange), 241b096b270105a9f62ec96e9617873b772514c32be00fd9c01dc589b2e98ce4 (blockclick), 8e88cbed3b6ad9b39a68d04bb2a1c77d8d748ab2d79ac251a988fb5d99795d6c (precision), 2ac30b8711e79e56574392b0f84f31e2fd3700ba48784b6c467546724214bb39 (sizemode), d07b32c109bcb22b3324f11ec50e2ed54c3d28646a1eddf6ea4db5faae73f74e (settings), 144b38734e1c8aeca089f948c78dd3b25a8f9d52760bb5c8c406cde3a0c942be (filterscreen), 3aee3a1df7174bbe1f32f45d038c99e8ad4a036fffe6fe6c57614f88401cfe0f (modtablemenu), e62f4986befe79d4ac63be58922c2314490be03de407de3204f48e5fb6767fd4 (freezeslider), 9584bdf7bb2686b9817b08e09476c92b43a4c4f6ab7ce033b36663efc83ebcf1 (freezectl), 8efca87be9fd0fb2a0a3cc663243e820d8c9031623573ba62976aadadc7cd990 (freezedrag), 879c18f900d04735c32582efdf653298e93182112b905fda0fcb17865d6c356b (ghostplane), ec2f6a84fce511233e67b3f186ef1aec50859bd47f3eb8643ffce52e7f8b51c0 (ghostplanecontrol), 32b1addf6857c15e98ea100751b22cc999fd3054085c228faa5601b303eb9717 (ghost), 2efc7f3dab651974cd1f0048704e8d6aa201993648742d14cf974bd887597b25 (ghostcontrol), 5bfe9c6b8b01176253f34debc964ed0d29f7ed2390ed65f946e5a8f92def65ed (ghostorphan), 493db7a9cfee51b2713389834897aae93dd398b3353ed1d11c5c1fea1cdee0b8 (ghostorphanrestored), verdict recorded (visuals: the Visual Settings page with Outer 0/255/0 and Inner 255/255/255, a green preview bar and "Break: shrink"; beamgreen: the green beam with white core and no red ribbon where beam shows the red ribbon and beamcontrol none; the other frames agree with their parsed readbacks, censuses and pixel differentials - see shots-51652760108/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said sengi; the sengi dispatch stalled in queue and was cancelled); single backend: no other backend tried for the accepted run

Coverage: the visuals menu (`visual_settings`/`visuals_menu`) `tested` (unit:
colour pack/unpack, slider mapping/knob/press, payload round trip, break style
read/scale/dim; in game: Y2 outer-green+red drag -> `colors 00FF00/FFFFFF`, green
beam pixels 330 vs red 0, restore, Break press -> `break fade`, Fade ghost
trace scale 1 vs Shrink 0.7777778); the colour draw read `tested` in game (the
aimed green beam frame vs the default red beam frame); the break style read by
the ghost draw `tested` in game (the draw traces and the fade/shrink holds); the
volume slider `blocked(no-audio-capture)` (the play surface exists at ee172b7,
the capture surface refuses without a live output device, the laser sound loop
is not carried; the probes are in the default leg); every earlier coverage row
stands re-proven by the same run's later phases.

### Package

0.2.25, **212991 B**, sha256
`1c4fbc0ad8b5ba695be9ec7256ac2a2bb36e0504267955c16364c49659229efe`, 183 files;
built twice byte-identical on the runner (`BUILD_CMP=identical`), `check`/`fits`
`EXIT:0` (`native-mod`, `native-1/ee172b7.../4b21053b...`, for 26.4.1),
deployed by `gh-slice.sh mirror` to `ports/mininggadgets/mininggadgets.hmod`.

### Changelog for 0.2.25

The settings screen's Visuals button now opens the gadget's visuals page:
six sliders set the laser's outer and inner RGB colours (with a two-colour
preview), and the Break button switches the ghost's break style between Shrink
and Fade. Both are stored on the gadget and read by the beam draw and the ghost
draw; `/mininggadgets info` reads back `colors <outer>/<inner>, break <style>`.
Proved in game on the hosted pipeline at Horizon ee172b7 (game 26.4.1): outer
green raised to 255 then outer red dragged to 0 read back `colors 00FF00/FFFFFF`
and the aimed frame drew 330 green beam pixels with 0 red (default red beam
frame: red ribbon), the break-style press read back `break fade` and the ghost
draw trace showed Fade at scale 1 vs Shrink at 0.78, both restored, SELFTEST
EXIT:1, and every earlier phase green. Also re-cut to ee172b7: `Screen.slots`
as `Vec<Option<[f32; 2]>>`, `block_container_facing` for the table's faces, the
`encode_payload` `&T` call, game 26.4.1. The volume slider is
`blocked(no-audio-capture)`: the pin can play a client sound but `ctl audio
record` refuses without a live output device and the laser sound loop is not
carried. Package: 183 files, 212991 B, sha256
1c4fbc0ad8b5ba695be9ec7256ac2a2bb36e0504267955c16364c49659229efe.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The client half remainder (deviations item 3): the laser sound loop (with the
volume slider bound to it once a capture surface exists), particles, the
first-person model animation and the ghost's regrow animation. Gate first
whether the pin's `ClientHost::play_local_sound` can be proven in a headless
hosted leg at all (the capture refuses without a live output device, so a
sound claim needs a different observable: e.g. a sound handle/`SoundRef` state
readback or a trace line at the play call, or close the sound loop
`blocked(no-audio-capture)` again with the probe). The smallest faithful piece
first: the first-person model animation (`hand_drawn` hook, already present in
the 0.2.13 gate) behind a screenshot leg read-open in the same hosted run.
Concrete assertion if expressible: holding the gadget and aiming at stone
draws the first-person gadget pose distinct from the stone-held control frame
(pixel readback in the held region quoted), while the same shot breaks the
stone at 200 FE; `SELFTEST=1` inverts the pixel expectation and must FAIL
EXIT:1 naming the observed count. Hosted pipeline per the standing GH-primary
procedure.

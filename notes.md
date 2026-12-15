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

1. **One pulse per right click, not a held use.** Upstream starts a 72,000-tick
   use and mines a block every tick while the button is held. Slice 1 fires once
   per click; a repeat is a second click. The dig time becomes the item cooldown.
2. **No renderblock ghost.** Upstream replaces each target with a ghost block
   that draws the original, cracks down over `hardness*30/toolSpeed` ticks and
   regrows if you look away. That needs a block entity with a client renderer
   (`render_shape` + API 19/20) and a per-block countdown; slice 1 breaks the
   block when the shot lands.
3. **No client half at all**: no beam, no laser sound loop, no particles, no
   first-person model animation, no settings screen (`MiningSettingScreen`) and
   no filter screen.
4. **No Modification Table menu** (`modificationtable` block now registered
   in 0.2.8, but its menu/screen and ghost filter inventory are not ported —
   see the modification table section below), so upgrades cannot be
   installed through a GUI in this port yet; the
   `/mininggadgets upgrade <name>` command is a **harness control** that writes
   the same `mininggadgets:upgrades` list the table would (precedent:
   `/powah set`, `/quarryplus area`), and `/mininggadgets table insert` /
   `extract` carry the table's own insert/extract semantics. `/mininggadgets
   energy` and `range` are the same kind of control.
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
   battery section below: capacity now derives from the installed tier (the
   creative fill-on-install behaviour remains unported).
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
  when inserted) is **not** implemented — recorded as the remaining battery gap.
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

#!/usr/bin/env bash
# In-game check for Mining Gadgets slice 1: the laser fires on right click,
# breaks the aimed block with its drop, and pays the gadget's own FE.
#
# A native SDK package (one flat `.hmod`, api 0.2) is compiled into the game by
# the launcher, so this script needs a game that CARRIES this port:
#
#     horizon-launcher native-build ports/mininggadgets --instance <i> --trust-native-code
#     GAME=<that instance's horizon-client> tools/e2e.sh
#
# `--dev-mod` does not apply: the package carries its own content, and a native
# `.hmod` cannot load on an unmodded game. CONTROL_GAME=<an unmodded launcher
# game> adds the control leg: the same ids must be unknown there, so the
# scenario cannot pass vacuously.
#
# Every mod command is typed with `ctl chat "/cmd"` because `ctl command` runs
# the console path and bypasses the mod's own command hook.
#
# The End, in the void at x=200 (away from the central island, its dragon egg
# and the ambient item entities of a generated level). The player is
# teleported first so the chunks the fills touch are loaded.
#
# Default run:
#  2  block-click beam clipping: a stone two blocks out is inside block reach
#     but past a beam of 1 (the slider drag writes it); the direct block click
#     must break nothing and keep the buffer, while the default beam 5 breaks
#     it at 200 FE (the no-drag control) and the restored beam breaks it again.
#     SELFTEST=1 inverts the clipped-click expectation and FAILs naming the
#     observed block and buffer.
#  1  precision mode: two 3 x 3 stone planes behind each other at range 3,
#     aimed west at the near one. With precision off the hold mines both (the
#     press pulse the near one, the held continuation the far one, 1800 FE
#     each); with precision on the hold mines the near plane only and the use
#     ends (ctl state using null), buffer exactly the near plane's price. The
#     Precision button on the gadget's own screen writes the flag, read back
#     by /mininggadgets info. SELFTEST=1 inverts the far-plane expectation and
#     FAILs naming the observed block.
#  0  size-mode cycle: with `size_2` (maximum range 5) the Mode control on the
#     gadget's own screen cycles the plane shape; a 5 x 5 stone wall aimed at
#     its west face is mined centred under Normal (rows 100..104) and shifted
#     up under Pathway (rows 101..105, upstream's up 3 / down 1), 25 cells at
#     5000 FE each time, and the /mininggadgets info line reads the mode with
#     no mode command sent. SELFTEST=1 inverts the expected Normal census and
#     FAILs naming the observed one.
#  Z  beam-range slider: the gadget's own settings screen hosts a draggable
#     slider (press, drag, release over its track); dragging it to the left
#     end writes beam 1 - the /mininggadgets info line reads it with no
#     command sent - and a stone 4 blocks out (past a 3-block block reach)
#     then survives a use at the unchanged buffer while the default beam
#     broke it at 200 FE; dragging back to the right end restores beam 5 and
#     the same block breaks. SELFTEST=1 inverts the post-drag readback
#     (expects 5) and FAILs naming the observed range.
#  Y  the standalone settings screen: sneak-use the held gadget opens its own
#     mod screen (state screen `mod`), a press on the Size control cycles the
#     mining range 1 -> 3 with no range command sent, a press off every control
#     changes nothing, and the `/mininggadgets info` line reads `range 3 of 3,
#     upgrades size_1` afterwards. SELFTEST=1 inverts that readback (expects 1)
#     and FAILs naming the observed range.
#  Y2 the visuals page: the Visuals button opens upstream's second screen, the
#     outer-green slider raised to 255 then the outer-red slider dragged to its
#     left end turns the laser from pure red to pure green (info readback and
#     the aimed beam frame: green pixels >= 20, red 0), the
#     break-style button flips Shrink -> Fade (`break fade`), a held ghost then
#     draws at scale 1 under Fade and scale < 1 under Shrink (the draw trace),
#     and both are restored to the defaults. SELFTEST=visuals inverts the
#     colour readback and FAILs naming the observed colours.
#  S  creative battery: the no-battery control reads its 1000000 capacity, a
#     known 10000 FE charge is set, and installing battery_creative (reply
#     parsed exact) fills the buffer to Integer.MAX_VALUE/Integer.MAX_VALUE -
#     upstream's insertButton does updatedMaxEnergy then receiveEnergy(max -
#     stored) for the creative tier. Clear restores 1000000 and the known
#     charge reads back 10000/1000000. SELFTEST=1 inverts the filled-buffer
#     expectation here (first failure of the run) and FAILs naming the buffer.
#  R  reload: a 3 x 3 plane (centre oak_log[axis=x], eight obsidian) behind a
#     wool wall stands as ghosts mid-hold; the world is saved (save-all) and
#     copied while they stand, the copy is scanned to prove the ghost payload
#     is really in it, and the relaunched copy regrows every cell - the centre
#     oak_log[axis=x], read by ctl block - with a frame differential against
#     the mid-hold frame. SELFTEST=1 inverts the centre-state expectation here
#     (first failure of the run).
#  P  plane ghost: a 3 x 3 deepslate plane behind a wool wall stands nine
#     renderblock ghosts mid-countdown (one census call), and the release
#     restores every cell property-exact (axis x/y/z by row, read per
#     cell), with the frame differential against the released control.
#     SELFTEST=1 inverts the nine-cell expectation here (first failure).
#  P2 freeze-delay slider: the settings screen's second slider writes the
#     gadget's freeze-delay component, the ghost idle sweep's timeout. A
#     plane is ghosted mid-hold, the held gadget is swapped out (the use
#     stops without a release, so nothing takes the ghosts back), and the
#     ticks until the sweep regrows them are counted on ctl state's clock:
#     the no-drag control keeps the ten-tick default, the 2-step drag waits
#     at most eight (at least three less than the control). SELFTEST=P2
#     inverts the dragged wait and FAILs naming the observed tick count.
#  Q  ghost: during a 4s hold the aimed cell behind the broken wool reads
#     mininggadgets:renderblock with the original block in its payload,
#     the mid-hold frame differs from the same aim after release (pixel
#     diff), and the release restores the obsidian for no further FE.
#     SELFTEST=1 inverts the mid-hold cell assertion here (first failure).
#  X  held use: a 2s hold pulse-breaks the near stone and accumulates
#     ~40 of the obsidian's 187 countdown ticks; release pays nothing
#     further (buffer exact, obsidian intact). A full 12s hold completes
#     the countdown and breaks it (-200 more). SELFTEST=1 inverts the
#     release buffer here (first failure of the run).
#  W  laser beam: aiming a held gadget draws the beam (red pixel
#     readback in the aimed frame, stone-held control reads zero),
#     then a fresh pulse shot breaks stone at 200 FE.
#  V  settings controls: shift-click installs size_1, the Size button
#     cycles range 1->3 (info readback exact, no range command), a 3x3
#     shot pays 1800 FE, the Size press wraps 3->1, and the fortune_1
#     toggle square switches it off (info reads (off) at base price).
#     SELFTEST=1 inverts the 3x3 buffer expectation here (first failure).
#  U  filter screen: the table menu's ghost slot takes a cobblestone
#     (parsed slot readback), the Mode button flips to blacklist and the
#     component reads back exact; with void installed the break voids
#     (ground 0, inventory 0, 210 FE); the Clear button empties the
#     component and the same break drops again. SELFTEST=1 inverts the
#     screen-void ground count here (first failure of the run).
#  T  modification table menu: placing the table and interacting opens its
#     container menu (parsed slot count); the gadget goes into slot 0
#     (click-slot), shift-clicking the fortune_1 then the magnet card
#     installs both (cards consumed), selecting the fortune card's square
#     and pressing Extract returns fortune_1 (not the most recent magnet;
#     a screenshot is taken with the selection in the same run when
#     MG_SCREENSHOT/SHOT_DIR is set), the info mid-way still lists magnet,
#     and the no-selection Extract takes the most recent card. SELFTEST=1
#     inverts the selected-extract card id here (a `SELFTEST=T` dispatch runs
#     only this family's inversion, since earlier phases invert first).
#  N  modification table command route: the
#     placed block reads mininggadgets:modificationtable; table insert
#     consumes the magnet card from the inventory and installs it (info
#     readback), extract returns the card, the plain upgrade command writes
#     the same list, silk switches fortune off on table insert, and breaking
#     the table drops its own item. SELFTEST=1 inverts the extract count.
#  M  light placer: in a dark pocket, the inactive shot leaves the air cell
#     in front of the aimed stone air (200 FE); with light_placer installed
#     the same shot breaks the stone and places mininggadgets:minerslight
#     there (100 FE more), and a second shot over the occupied cell charges
#     no light fee. SELFTEST=1 inverts the minerslight expectation.
#  L  freezing: without the upgrade a stone break leaves its water/lava
#     neighbours untouched (200 FE); with freezing installed the same break
#     converts still water to packed ice and still lava to obsidian (100 FE
#     per converted cell on top of the 200). Flowing-water conversion is
#     unit-proven only: this engine ticks fluids synchronously on neighbour
#     changes, so a placed flowing cell drains before the freeze snapshot
#     and a source does not establish lateral flow within harness waits.
#     SELFTEST=1 inverts the packed-ice expectation and FAILs here.
#  K  filters + void: the filter readback starts empty/whitelist; with void
#     installed and NO filters the break still drops (upstream allows) at
#     210 FE; a blacklist cobblestone filter then voids the stone break
#     (ground 0, inventory 0, 210 FE), magnet+void still voids (235 FE, void
#     is the outer gate), clearing the filter re-allows through the magnet
#     route, and clearing the upgrades restores the plain 200 FE drop.
#     SELFTEST=1 inverts the voided ground expectation and FAILs here.
#  J  magnet drops: inactive, a stone break puts its cobblestone on the ground
#     (ground 1, inventory 0, 200 FE); with the magnet upgrade installed (reply
#     parsed exact) the same break puts it in the inventory instead (ground 0,
#     inventory +1, 225 FE = base 200 + magnet 25). SELFTEST=1 inverts the
#     inventory expectation and FAILs here naming the observed count.
#  I  battery capacity: with no battery the info denominator is 1000000; the
#     battery_1 upgrade (reply parsed exact) raises it to 2000000 (upstream
#     Config battery1 default, UpgradeBatteryLevels tier 1), 1500000 FE then
#     reads back, a second battery tier is refused with the denominator
#     unchanged, and clear restores 1000000/10000 for phase A. SELFTEST=1
#     inverts the tier-1 denominator expectation and FAILs here, naming the
#     observed 2000000.
#  A  a stone block at 202,101,0 aimed at its west face -> it becomes air, it
#     drops one cobblestone, and the buffer falls by exactly 200 FE;
#  B  a chest (a block entity) in the same spot -> it stays, no FE is spent
#     (upstream refuses block entities);
#  C  bedrock (hardness -1) -> it stays, no FE is spent (unbreakable);
#  D  a 3 x 3 stone wall with the `size_1` upgrade and range 3 -> all nine
#     blocks go for 1,800 FE, so the plane really is the aimed face;
#  E  the same wall with 300 FE, below the plane's 1,800 FE reserve -> nothing
#     breaks and the buffer is untouched;
#  F  a flat buffer does nothing at all.
#
# SELFTEST=1 inverts the first inverted assertion of the run (2's clipped-click
# block and buffer, then 1's far-plane block, then 0's Normal census, then Z's
# post-drag beam readback, then S's filled buffer, ...): FAIL naming the
# observed value, with the phases after it unreachable.
set -Eeuo pipefail
export LC_ALL=C
[ -z "${MG_DEBUG:-}" ] || set -x

CLONE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite
PORT=$CLONE/ports/mininggadgets
PIN_BIN=$CLONE/ports/_shared/bin/horizon-ee172b7
CTL=${CTL:-$PIN_BIN/horizon-ctl}
# A launcher-built game carrying this package (see the header). There is no
# default: `tools/horizon.py build` produced a game with a `mixins/` bundle, a
# shape that no longer loads.
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.4.1}}
SOCK=${SOCK:-/tmp/opencode/mininggadgets-e2e.sock}
SELFTEST=${SELFTEST:-0}
KEEP=${KEEP:-0}
WORLD=MiningGadgetsE2E
# Where the arena stands: the End's void, far from the central island.
X0=200

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -n "$GAME" ] || {
    echo "set GAME=<a launcher-built horizon-client carrying this package>" >&2
    echo "(horizon-launcher native-build $PORT --instance <i> --trust-native-code)" >&2
    exit 1
}
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

mkdir -p /tmp/opencode
SCRATCH=$(mktemp -d /tmp/opencode/mininggadgets-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
export MG_BEAM_TRACE=1
mkdir -p "$(dirname "$SOCK")" "$XDG_CONFIG_HOME"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
say() { ctl chat "/$1" >/dev/null; }
fail() { echo "FAIL: $*" >&2; ctl logs --lines 60 >&2 || true; exit 1; }
on_error() { echo "FAIL: line $1: '$2' exited $?" >&2; ctl logs --lines 40 >&2 || true; }
trap 'on_error "$LINENO" "$BASH_COMMAND"' ERR

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "$KEEP" = 1 ]; then
        echo "kept scratch: $SCRATCH" >&2
    else
        rm -rf "$SCRATCH" 2>/dev/null || true
    fi
    # Last line of every run: `check-e2e-logs.py` reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT

# `/mininggadgets info`'s line for the held gadget. `ctl messages` lists the
# newest chat lines first, so the first match is the newest; a fresh reply is
# required (it differs from the last readback: its tick advanced), so a reply
# still in flight cannot silently read back the previous line.
info() {
    local line="" prev="" i
    [ -f "$SCRATCH/.last-info" ] && prev=$(cat "$SCRATCH/.last-info")
    for i in $(seq 1 5); do
        say "mininggadgets info"
        ctl wait 8 >/dev/null
        line=$(ctl messages 12 | jq -r '.chat[]' | grep -E 'Mining Gadget:|Hold a Mining Gadget' | head -n 1 || true)
        if [ -n "$line" ] && [ "$line" != "$prev" ]; then
            printf '%s\n' "$line" > "$SCRATCH/.last-info"
            printf '%s\n' "$line"
            return
        fi
    done
    printf '%s\n' "$line"
}
# The held gadget's charge, parsed out of that line.
energy() {
    local line
    line=$(info)
    echo "  $line" >&2
    sed -n 's/.*: \([0-9][0-9]*\)\/[0-9][0-9]* FE.*/\1/p' <<<"$line"
}
expect_energy() { # expect_energy AMOUNT
    local got
    got=$(energy)
    [ -n "$got" ] || fail "the gadget answered no charge at all"
    [ "$got" = "$1" ] || fail "the buffer is $got FE, expected $1"
    echo "  buffer: $got FE"
}
# The capacity denominator of the same info line (`<energy>/<capacity> FE`).
capacity_of() {
    local line
    line=$(info)
    echo "  $line" >&2
    sed -n 's/.*: [0-9][0-9]*\/\([0-9][0-9]*\) FE.*/\1/p' <<<"$line"
}
expect_capacity() { # expect_capacity AMOUNT
    local got
    got=$(capacity_of)
    [ -n "$got" ] || fail "the gadget answered no capacity at all"
    [ "$got" = "$1" ] || fail "the capacity denominator is $got FE, expected $1"
    echo "  capacity: $got FE"
}
# A mod command's own reply line, parsed out of chat (the upgrade answers).
reply_of() { # reply_of COMMAND PATTERN
    say "$1"
    ctl wait 12 >/dev/null
    ctl messages 12 | jq -r '.chat[]' | grep -m1 "$2" || true
}
# The block name at a position.
block_name() { ctl block "$1" "$2" "$3" | jq -r '.name // .block // empty'; }
# The canonical block state text at a position (block id plus every property,
# the same text `Host::block_state_string` writes and `/setblock` reads).
block_state() { ctl block "$1" "$2" "$3" | jq -r '.state // empty'; }
# How many cells of each row y0..y1 across z0..z1 at x are air, as
# `y<y>=<count>` words: a mined plane's census.
plane_census() { # plane_census X Y0 Y1 Z0 Z1
    local x=$1 y0=$2 y1=$3 z0=$4 z1=$5 out="" y z n
    for ((y = y0; y <= y1; y++)); do
        n=0
        for ((z = z0; z <= z1; z++)); do
            [ "$(block_name "$x" "$y" "$z")" = "minecraft:air" ] && n=$((n + 1))
        done
        out+="y$y=$n "
    done
    echo "${out% }"
}
# Cobblestone the world holds: on the ground plus in the player's inventory.
ground_cobble() {
    ctl entities 16 item \
        | jq '[.entities[] | select(.kind == "item" and .item.item == "minecraft:cobblestone") | .item.count] | add // 0'
}
held_cobble() {
    ctl inventory | jq -r '.counts["minecraft:cobblestone"] // 0'
}
card_count() { # card_count ITEM_ID
    ctl inventory | jq -r --arg id "$1" '.counts[$id] // 0'
}
ground_item() { # ground_item ITEM_ID
    ctl entities 16 item \
        | jq --arg id "$1" '[.entities[] | select(.kind == "item" and .item.item == $id) | .item.count] | add // 0'
}
cobble() {
    echo $(( $(ground_cobble) + $(held_cobble) ))
}
clear_cobble() {
    ctl command "clear @s minecraft:cobblestone" >/dev/null 2>&1 || true
    ctl command "kill @e[type=minecraft:item]" >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
}

launch() { # launch [WORLD]
    local world=${1:-$WORLD}
    rm -f "$SOCK"
    cd "$SCRATCH"
    "$CTL" --socket "$SOCK" launch \
        --game "$GAME" --world "$world" --seed 20261105 --creative --offscreen --wait \
        --resources "$RES" >/dev/null
    ctl wait-ready 120
    # The package is compiled into the game: its ids are the proof it loaded, and
    # the gadget check below fails loudly when they are unknown.
    ctl wait 40
}

# The End's void at X0: a stone floor and clear air above it. The player is
# teleported first, so the chunks the fills touch are loaded (a fill in an
# unloaded chunk answers "That position is not loaded").
arena() {
    ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
    local loaded=false
    for _ in $(seq 1 120); do
        ctl wait 5 >/dev/null
        if [ "$(ctl block "$X0" 100 0 | jq -r '.loaded // false')" = true ]; then
            loaded=true
            break
        fi
    done
    [ "$loaded" = true ] || fail "the End arena chunk never loaded"
    ctl command "execute in minecraft:the_end run fill $((X0 - 4)) 100 -4 $((X0 + 8)) 100 4 minecraft:stone" >/dev/null
    ctl wait 4 >/dev/null
    ctl command "execute in minecraft:the_end run fill $((X0 - 4)) 101 -4 $((X0 + 8)) 106 4 minecraft:air" >/dev/null
    ctl wait 4 >/dev/null
    ctl command "execute in minecraft:the_end run kill @e[type=!player]" >/dev/null
    ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
    ctl wait 20
    [ "$(block_name "$X0" 100 0)" = "minecraft:stone" ] || fail "the arena floor is not stone"
    local above
    above=$(block_name "$X0" 101 0)
    [ "$above" = "minecraft:air" ] || fail "the arena air above the floor is '$above', not air"
}

# Aim at a block's west face (the player stands west of it) and fire. The
# click's own reply is quoted in the log: `use-item` exits non-zero when the
# click changed nothing, which is exactly what a refused target does.
fire_at() { # fire_at X Y Z
    local aim click
    aim=$(ctl look-at-block "$1" "$2" "$3" west 2>&1) || fail "cannot aim at $1,$2,$3: $aim"
    ctl wait 2 >/dev/null
    click=$(ctl use-item 2>&1) || true
    echo "  use-item: $(tr -d '\n' <<<"$click" | cut -c1-160)"
    ctl wait 20 >/dev/null
}
# Like fire_at, but reads happen before a ground drop's 10-tick pickup
# delay lets the player collect it (the ground-count legs).
fire_at_fast() { # fire_at_fast X Y Z
    local aim click
    aim=$(ctl look-at-block "$1" "$2" "$3" west 2>&1) || fail "cannot aim at $1,$2,$3: $aim"
    ctl wait 2 >/dev/null
    click=$(ctl use-item 2>&1) || true
    echo "  use-item: $(tr -d '\n' <<<"$click" | cut -c1-160)"
    ctl wait 4 >/dev/null
}
# Two 3 x 3 stone planes behind each other (x and x+1), for the precision
# hold: the press pulse mines the near plane, the held continuation counts
# the far one down.
refill_planes() {
    ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -1 $((X0 + 2)) 103 1 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run fill $((X0 + 3)) 101 -1 $((X0 + 3)) 103 1 minecraft:stone" >/dev/null
    ctl wait 4 >/dev/null
}
# How many of a 3 x 3 plane at x, y101..103, z-1..1 are still stone.
plane_stone() { # plane_stone X
    local x=$1 n=0 y z
    for ((y = 101; y <= 103; y++)); do
        for ((z = -1; z <= 1; z++)); do
            [ "$(block_name "$x" "$y" "$z")" = "minecraft:stone" ] && n=$((n + 1))
        done
    done
    echo "$n"
}

# Open the modification table's menu: stand near it and look at it, holding
# the stone - a held gadget claims the click in `right_click_block` (the
# laser fires and cancels) and the table's own use never runs, so no menu
# opens (measured hosted run 49532495977: screen stayed `playing`). Stand
# west of the table, over the arena floor (196..208 x, -4..4 z): the
# disenchanting_table z+3 spot would be past the floor edge here and the
# player falls into the void (run 49533191381: screen=`dead`).
open_table_menu() { # x y z [held-item]
    local reply
    ctl tp "$(($1 - 3)).5" "$(($2 + 1))" "$3.5" >/dev/null
    ctl look-at-block "$1" "$2" "$3" west >/dev/null 2>&1 || true
    ctl select "${4:-minecraft:stone}" >/dev/null
    ctl wait 4 >/dev/null
    echo "  held: $(ctl inventory | jq -c '{selected, hotbar: [.hotbar[] | select(.item != null) | {slot, item}]}')"
    reply=$(ctl interact "$1" "$2" "$3" west 2>&1 | tr -d '\n' | cut -c1-300)
    echo "  interact(stone-held): $reply"
    ctl wait 10 >/dev/null
    if ctl wait-for screen container --timeout 5 >/dev/null 2>&1; then
        return 0
    fi
    echo "  menu after interact: $(ctl menu 2>&1 | head -c 300)"
    # Variant 2: crosshair use-item with the stone still held.
    ctl look-at-block "$1" "$2" "$3" west >/dev/null 2>&1 || true
    ctl wait 2 >/dev/null
    reply=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-300)
    echo "  use-item(stone-held): $reply"
    ctl wait 10 >/dev/null
    if ctl wait-for screen container --timeout 5 >/dev/null 2>&1; then
        return 0
    fi
    echo "  menu after use-item: $(ctl menu 2>&1 | head -c 300)"
    # Variant 3: empty hand (the selected slot's stone cleared).
    ctl command "clear @s minecraft:stone" >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    reply=$(ctl interact "$1" "$2" "$3" west 2>&1 | tr -d '\n' | cut -c1-300)
    echo "  interact(empty-hand): $reply"
    ctl wait 10 >/dev/null
    if ctl wait-for screen container --timeout 5 >/dev/null 2>&1; then
        return 0
    fi
    echo "  block: $(ctl block "$1" "$2" "$3")"
    echo "  state: $(ctl state | jq -c '{screen, selected, pos: .player.position, target}')"
    echo "  menu after empty-hand: $(ctl menu 2>&1 | head -c 300)"
    fail "the table did not open a menu (screen=$(ctl state | jq -r '.screen // ""'))"
}

# Take the table's slot-0 gadget out into an empty inventory slot, close the
# menu and return its /mininggadgets info line with the gadget in hand.
table_take_gadget() {
    ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300"
    ctl wait 2 >/dev/null
    local empty
    # Prefer an empty hotbar slot (screen slots 0..8) so `ctl select` finds the
    # gadget again; a main-inventory deposit would leave the held item elsewhere.
    empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 9 and (.item == null)) | .slot] | .[0] // ""')
    if [ -z "$empty" ]; then
        empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
    fi
    [ -n "$empty" ] || fail "no empty inventory slot to deposit the gadget into"
    ctl click-slot "$empty" >/dev/null || fail "cannot deposit the gadget into slot $empty"
    ctl wait 4 >/dev/null
    ctl close >/dev/null 2>&1 || true
    ctl wait-for screen playing --timeout 5 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl select mininggadgets:mininggadget >/dev/null
    ctl wait 4 >/dev/null
    info
}

# Put the held gadget back into the table's slot 0 (the menu opens first).
table_put_gadget() {
    open_table_menu $((X0 + 2)) 101 3
    local src
    src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
    [ -n "$src" ] || fail "the gadget is not in the inventory slots"
    ctl click-slot "$src" >/dev/null || fail "cannot pick up the gadget from slot $src"
    ctl wait 2 >/dev/null
    ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300"
    ctl wait 6 >/dev/null
}

echo "== launch (The End arena, content + native bundle) =="
launch
arena

# Survival: a creative break drops nothing (the player-authorized path is vanilla's, and the shot now
# goes through it), and the drop is what phase A counts.
ctl command "gamemode survival" >/dev/null
ctl wait 4 >/dev/null

echo "== give the gadget and charge it =="
ctl give mininggadgets:mininggadget 1 >/dev/null \
    || fail "this game does not know mininggadgets:mininggadget (the control leg is the same Nightly without the package)"
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl inventory | jq -e '[.hotbar[] | select(.item == "mininggadgets:mininggadget")] | length >= 1' >/dev/null \
    || fail "the gadget item did not register: $(ctl inventory | jq -c '{hotbar,main}')"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== volume gate: audio capture is not available (blocked(no-audio-capture)) =="
# The volume slider drives the laser sound loop, which this port does not
# carry. The pin CAN play a client sound (ClientHost::play_local_sound,
# c666da0), but `ctl audio record` captures only a live output's final mix
# ("no audio output stream is open: audio capture needs a live output
# device"), and neither this harness (HORIZON_NO_AUDIO=1) nor a hosted
# runner (no audio device) has one. Probed here, not assumed: the replies
# are the evidence.
a_status=$(ctl audio status 2>&1 | tr -d '\n' | cut -c1-300) || true
echo "  audio status: $a_status"
a_rec=$(ctl audio record start /tmp/opencode/mg-audio-probe.wav 2>&1 | tr -d '\n' | cut -c1-300) || true
echo "  audio record start: $a_rec"
ctl audio record stop >/dev/null 2>&1 || true
rm -f /tmp/opencode/mg-audio-probe.wav

echo "== 2: a block click beyond the beam does not fire =="
# Upstream ray-casts the beam range on every use tick (MiningGadget.java:422-427)
# before it collects, so a direct block click - the game's block reach, 4.5 - is
# still clipped by the beam. A stone two blocks out is inside block reach but
# past a beam of 1: the click must break nothing and pay nothing. At the default
# beam 5 the same click breaks it at 200 FE, and dragging back restores that.
# SELFTEST=1 inverts the clipped-click expectation and FAILs naming the
# observed block and buffer.
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
two_block=$(block_name $((X0 + 2)) 101 0)
[ "$two_block" = "minecraft:air" ] \
    || fail "the default beam did not break the clicked block ('$two_block')"
expect_energy 9800
echo "  the no-drag control broke the clicked block, buffer 9800 FE"
# Re-place it and drag the beam slider to its left end (beam 1).
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || fail "cannot aim at the clipping stone"
ctl wait 2 >/dev/null
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
two_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item: $two_use"
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not open for the clipping leg"
two_drag=$(ctl drag-at 130 65 80 65 16 65 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 130,65 -> 16,65: $two_drag"
ctl wait 10 >/dev/null
two_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    two_shot="$(dirname "$MG_SCREENSHOT")/blockclick.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    two_shot="$SHOT_DIR/blockclick.png"
fi
if [ -n "$two_shot" ]; then
    ctl screenshot "$two_shot" >/dev/null 2>&1 || fail "the block-click screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
two_info=$(info)
echo "  info after the left-end drag: $two_info"
case "$two_info" in
    *"beam 1,"*) ;;
    *) fail "the beam did not shorten for the clipping leg: '$two_info'" ;;
esac
fire_at $((X0 + 2)) 101 0
two_block=$(block_name $((X0 + 2)) 101 0)
two_energy=$(energy)
echo "  clipped click: block '$two_block', buffer $two_energy FE"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the clipped click DID break the block"
    [ "$two_block" = "minecraft:air" ] \
        || fail "block-click clipping: block '$two_block' with buffer $two_energy FE, expected the inverted air (the beam did not clip the click)"
else
    [ "$two_block" = "minecraft:stone" ] \
        || fail "a block click beyond the beam broke the block ('$two_block')"
    [ "$two_energy" = 9800 ] \
        || fail "a block click beyond the beam paid: buffer $two_energy FE, expected 9800"
fi
# Back to the right end: the same click breaks it again.
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
two_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not reopen for the clipping leg"
two_drag=$(ctl drag-at 16 65 80 65 130 65 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 16,65 -> 130,65: $two_drag"
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
fire_at $((X0 + 2)) 101 0
two_block=$(block_name $((X0 + 2)) 101 0)
[ "$two_block" = "minecraft:air" ] || fail "the restored beam did not break the clicked block ('$two_block')"
expect_energy 9600
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== 1: precision mode (a held use ends after the first plane while on) =="
# Two 3 x 3 stone planes behind each other at range 3 (size_1), aimed west at
# the near one's centre. The press pulse mines the near plane; the held
# continuation counts the far plane down (~16 ticks) and mines it too -
# unless precision mode is on, which ends the use after the first plane
# (upstream's stopUsingItem in its block countdown). SELFTEST=1 inverts the
# far-plane expectation and FAILs naming the observed block.
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
# Control leg: precision off (the default) - the hold mines both planes.
refill_planes
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 \
    || fail "cannot aim at the near plane for the precision leg"
ctl wait 2 >/dev/null
ctl use-item --hold 3 >/dev/null 2>&1 &
one_hold=$!
wait $one_hold 2>/dev/null || true
ctl wait 10 >/dev/null
one_near=$(plane_stone $((X0 + 2)))
one_far=$(plane_stone $((X0 + 3)))
echo "  precision off: near plane $one_near stone, far plane $one_far stone"
[ "$one_near" = 0 ] \
    || fail "precision off: the near plane still has $one_near stone cells after the hold"
[ "$one_far" = 0 ] \
    || fail "precision off: the far plane still has $one_far stone cells after the hold (the held continuation did not mine it)"
expect_energy 6400
clear_cobble
# Precision on: the same hold mines the near plane only and ends the use.
refill_planes
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 \
    || fail "cannot aim at the near plane for the precision press"
ctl wait 2 >/dev/null
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
one_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item: $one_use"
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] \
    || fail "the settings screen did not open for the precision press"
one_press=$(ctl click-at 176 80 2>&1 | tr -d '\n' | cut -c1-200)
echo "  precision press click-at 176,80: $one_press"
ctl wait 10 >/dev/null
one_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    one_shot="$(dirname "$MG_SCREENSHOT")/precision.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    one_shot="$SHOT_DIR/precision.png"
fi
if [ -n "$one_shot" ]; then
    ctl screenshot "$one_shot" >/dev/null 2>&1 || fail "the precision screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
one_info=$(info)
echo "  info after the precision press: $one_info"
case "$one_info" in
    *"precision on,"*) ;;
    *) fail "the info line after the precision press is '$one_info'" ;;
esac
# The press wrote only the flag: the other controls read as before.
case "$one_info" in
    *"range 3 of 3,"*"beam 5, mode auto,"*) ;;
    *) fail "the precision press moved another control: '$one_info'" ;;
esac
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 \
    || fail "cannot aim at the near plane for the precision hold"
ctl wait 2 >/dev/null
ctl use-item --hold 3 >/dev/null 2>&1 &
one_hold=$!
wait $one_hold 2>/dev/null || true
one_using=$(ctl state | jq -c '.using')
ctl wait 10 >/dev/null
one_near=$(plane_stone $((X0 + 2)))
one_far_block=$(block_name $((X0 + 3)) 102 0)
echo "  precision on: near plane $one_near stone, far centre '$one_far_block', using $one_using"
[ "$one_near" = 0 ] \
    || fail "precision on: the near plane still has $one_near stone cells after the hold"
[ "$one_using" = null ] \
    || fail "precision on: the item is still in use after the hold ($one_using)"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the far plane did NOT stay intact"
    [ "$one_far_block" = "minecraft:air" ] \
        || fail "the far plane is '$one_far_block' after the precision hold, expected the inverted air"
else
    [ "$one_far_block" = "minecraft:stone" ] \
        || fail "the far plane is '$one_far_block' after the precision hold, expected it intact"
fi
expect_energy 8200
# Back to the default for the later phases: press Precision again.
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 || true
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
ctl use-item >/dev/null 2>&1 || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
ctl click-at 176 80 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
one_info=$(info)
echo "  info after the restore press: $one_info"
case "$one_info" in
    *"precision off,"*) ;;
    *) fail "the precision did not restore to off: '$one_info'" ;;
esac
# Clear the planes and restore the entry state the later phases expect.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -1 $((X0 + 3)) 103 1 minecraft:air" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble
ctl wait 20 >/dev/null

echo "== 0: size-mode cycle (Normal vs Pathway moves the mined cells) =="
# size_2 -> maximum range 5, so the shape branch (range > 3) applies and the
# plane is 25 cells. The wall is the aimed west face; aimed at y=102, Normal
# keeps the plane centred (y 100..104) and Pathway shifts it up (y 101..105,
# upstream's up 3 / down 1). The Mode control on the gadget's own screen is
# the only mode writer: the info readback and the row census are what the
# presses change. SELFTEST=1 inverts the expected Normal census.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -3 $((X0 + 2)) 105 3 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets upgrade size_2"
ctl wait 12 >/dev/null
say "mininggadgets range 5"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
zero_info=$(info)
echo "  info before any press (the no-press control): $zero_info"
case "$zero_info" in
    *"mode auto,"*) ;;
    *) fail "the default mode readback is '$zero_info'" ;;
esac
zero_pressed=0
press_mode() {
    ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 || fail "cannot aim at the size-mode wall"
    ctl wait 2 >/dev/null
    ctl key shift down >/dev/null
    ctl wait 4 >/dev/null
    ctl use-item >/dev/null 2>&1 || true
    ctl key shift up >/dev/null
    ctl wait 10 >/dev/null
    [ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not open for the size-mode press"
    local reply
    reply=$(ctl click-at 70 50 2>&1 | tr -d '\n' | cut -c1-200)
    echo "  mode press click-at 70,50: $reply"
    ctl wait 10 >/dev/null
    local shot=""
    if [ -n "${MG_SCREENSHOT:-}" ]; then
        shot="$(dirname "$MG_SCREENSHOT")/sizemode.png"
    elif [ -n "${SHOT_DIR:-}" ]; then
        shot="$SHOT_DIR/sizemode.png"
    fi
    if [ "$zero_pressed" = 0 ] && [ -n "$shot" ] && [ "$SELFTEST" != 1 ]; then
        ctl screenshot "$shot" >/dev/null 2>&1 || fail "the size-mode screenshot failed"
        echo "  screenshot saved (read-opened by the agent after this run)"
    fi
    zero_pressed=1
    ctl key esc tap >/dev/null 2>&1 || true
    ctl wait 6 >/dev/null
}
press_mode
zero_normal=$(info)
echo "  info after the first Mode press: $zero_normal"
case "$zero_normal" in
    *"mode normal,"*) ;;
    *) fail "the info line after the first Mode press is '$zero_normal'" ;;
esac
clear_cobble
fire_at $((X0 + 2)) 102 0
normal_census=$(plane_census $((X0 + 2)) 100 105 -2 2)
echo "  normal census: $normal_census"
expect_energy 5000
# The wall again (the floor row too: Normal mined it), then a second press:
# normal -> pathway.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 100 -3 $((X0 + 2)) 105 3 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
press_mode
zero_pathway=$(info)
echo "  info after the second Mode press: $zero_pathway"
case "$zero_pathway" in
    *"mode pathway,"*) ;;
    *) fail "the info line after the second Mode press is '$zero_pathway'" ;;
esac
clear_cobble
fire_at $((X0 + 2)) 102 0
pathway_census=$(plane_census $((X0 + 2)) 100 105 -2 2)
echo "  pathway census: $pathway_census"
expect_energy 5000
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the Normal census is the inverted Pathway one"
    [ "$normal_census" = "y100=0 y101=5 y102=5 y103=5 y104=5 y105=5" ] \
        || fail "the Normal census is not the inverted Pathway census: $normal_census"
else
    [ "$normal_census" = "y100=5 y101=5 y102=5 y103=5 y104=5 y105=0" ] \
        || fail "the Normal census is '$normal_census', expected the centred plane"
    [ "$pathway_census" = "y100=0 y101=5 y102=5 y103=5 y104=5 y105=5" ] \
        || fail "the Pathway census is '$pathway_census', expected the shifted plane"
fi
# Cycle the mode back to auto (pathway -> auto): the press is the only writer,
# and the later phases start from the default. The wall is refilled first so
# the sneak-use has a block to aim at.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -3 $((X0 + 2)) 105 3 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
press_mode
zero_restored=$(info)
echo "  info after the restore press: $zero_restored"
case "$zero_restored" in
    *"mode auto,"*) ;;
    *) fail "the mode did not restore to auto: '$zero_restored'" ;;
esac
# Clear the wall above the arena floor and restore the entry state.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -3 $((X0 + 2)) 105 3 minecraft:air" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== Z: beam-range slider (a left-end drag shortens the beam; shots follow it) =="
# A stone block 4 blocks out: past the 2-block block-interaction reach set
# below (the server checks it with a +1 buffer, so an effective 3 against a
# ~3.6 distance: the block click cannot fire it) but within the default beam 5.
# The slider drag writes the gadget's beam_range component; the air-use
# ray-cast and the beam draw read it. SELFTEST=1 inverts the readback after
# the left-end drag and FAILs naming the observed range.
ctl command "execute in minecraft:the_end run setblock $((X0 + 4)) 101 0 minecraft:stone" >/dev/null
ctl command "attribute @s minecraft:block_interaction_range base set 2" >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
z_info=$(info)
echo "  info before any drag (the no-drag control): $z_info"
case "$z_info" in
    *"beam 5,"*) ;;
    *) fail "the default beam readback is '$z_info'" ;;
esac
# Control shot: the default beam reaches the block (the block click cannot:
# the effective interaction range is 3, the distance ~3.6).
ctl look-at $((X0 + 4)) 101.5 0.5 >/dev/null 2>&1 || fail "cannot aim at the beam-range stone"
ctl wait 2 >/dev/null
z_click=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
echo "  default-beam use-item: $z_click"
ctl wait 20 >/dev/null
z_block=$(block_name $((X0 + 4)) 101 0)
[ "$z_block" = "minecraft:air" ] || fail "the default beam did not reach the block ('$z_block')"
expect_energy 9800
# Re-place it, open the settings screen and drag the slider to its left end.
ctl command "execute in minecraft:the_end run setblock $((X0 + 4)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
ctl look-at $((X0 + 4)) 101.5 0.5 >/dev/null 2>&1 || true
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
z_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item: $z_use"
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not open for the slider leg"
z_drag=$(ctl drag-at 130 65 80 65 16 65 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 130,65 -> 16,65: $z_drag"
ctl wait 10 >/dev/null
z_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    z_shot="$(dirname "$MG_SCREENSHOT")/beamrange.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    z_shot="$SHOT_DIR/beamrange.png"
fi
if [ -n "$z_shot" ]; then
    ctl screenshot "$z_shot" >/dev/null 2>&1 || fail "the beam-range screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
z_info=$(info)
echo "  info after the left-end drag: $z_info"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the beam range did NOT shorten"
    case "$z_info" in
        *"beam 5,"*) ;;
        *) fail "the beam range after the left-end drag is not the inverted 5: $z_info" ;;
    esac
else
    case "$z_info" in
        *"beam 1,"*) ;;
        *) fail "the info line after the left-end drag is '$z_info'" ;;
    esac
fi
# The same block is beyond the shortened beam: the shot breaks nothing and
# pays nothing.
ctl look-at $((X0 + 4)) 101.5 0.5 >/dev/null 2>&1 || true
ctl wait 2 >/dev/null
z_click=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
echo "  shortened-beam use-item: $z_click"
ctl wait 20 >/dev/null
z_block=$(block_name $((X0 + 4)) 101 0)
[ "$z_block" = "minecraft:stone" ] || fail "the shortened beam still broke the block ('$z_block')"
expect_energy 9800
# Back to the right end: the beam is the default again and the block breaks.
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
z_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not reopen for the slider leg"
z_drag=$(ctl drag-at 16 65 80 65 130 65 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 16,65 -> 130,65: $z_drag"
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
z_info=$(info)
echo "  info after the right-end drag: $z_info"
case "$z_info" in
    *"beam 5,"*) ;;
    *) fail "the info line after the right-end drag is '$z_info'" ;;
esac
ctl look-at $((X0 + 4)) 101.5 0.5 >/dev/null 2>&1 || true
ctl wait 2 >/dev/null
z_click=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
echo "  restored-beam use-item: $z_click"
ctl wait 20 >/dev/null
z_block=$(block_name $((X0 + 4)) 101 0)
[ "$z_block" = "minecraft:air" ] || fail "the restored beam did not break the block ('$z_block')"
expect_energy 9600
# Restore the reach and the known charge the later phases expect.
ctl command "attribute @s minecraft:block_interaction_range base reset" >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== Y: standalone settings screen (sneak-use opens it; Size press cycles the range) =="
# A gadget with size_1 and range 1. The Size control on the gadget's own
# screen must move the range to its maximum with no range command sent after
# the press; a press off every control must change nothing. SELFTEST=1
# inverts the readback and FAILs naming the observed range.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
y_before=$(info)
echo "  info before the press: $y_before"
case "$y_before" in
    *"range 1 of 3, upgrades size_1,"*) ;;
    *) fail "the info line before the Size press is '$y_before'" ;;
esac
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || fail "cannot aim at the stone for the settings leg"
ctl wait 2 >/dev/null
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
y_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item: $y_use"
ctl wait 10 >/dev/null
y_screen=$(ctl state | jq -r '.screen // ""')
echo "  screen after the sneak-use: $y_screen"
[ "$y_screen" = "mod" ] || fail "the settings screen did not open (screen is '$y_screen', expected mod)"
# Size button at panel point 86,35: range 1 -> 3.
y_press=$(ctl click-at 86 35 2>&1 | tr -d '\n' | cut -c1-200)
echo "  size press click-at 86,35: $y_press"
ctl wait 10 >/dev/null
# A press off every control changes nothing (a second Size press would wrap;
# 150,50 is right of the beam slider's track, on the panel only).
y_miss=$(ctl click-at 150 50 2>&1 | tr -d '\n' | cut -c1-200)
echo "  off-control press click-at 150,50: $y_miss"
ctl wait 10 >/dev/null
y_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    y_shot="$(dirname "$MG_SCREENSHOT")/standalonesettings.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    y_shot="$SHOT_DIR/standalonesettings.png"
fi
if [ -n "$y_shot" ]; then
    ctl screenshot "$y_shot" >/dev/null 2>&1 || fail "the standalone settings screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
y_info=$(info)
echo "  info after the Size press: $y_info"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the range did NOT cycle"
    case "$y_info" in
        *"range 1 of 3, upgrades size_1,"*) ;;
        *) fail "the range after the Size press is not the inverted 1: $y_info" ;;
    esac
else
    case "$y_info" in
        *"range 3 of 3, upgrades size_1,"*) ;;
        *) fail "the info line after the Size press is '$y_info'" ;;
    esac
fi
# Restore the entry state the later phases expect.
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== Y2: visuals page (colour sliders drive the beam; break style drives the ghost) =="
# Upstream's second settings screen (MiningVisualsScreen): six 0..255 colour
# sliders (outer/inner RGB), the two-bar preview and the break-style button
# (Shrink/Fade). The outer green slider raised to 255 then the outer red slider
# dragged to its left end turns the laser from pure red (FF0000) to pure green
# (00FF00): the info line and the aimed beam frame both change. SELFTEST=1 (or
# SELFTEST=visuals) inverts the colour readback and FAILs naming the observed
# colours.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
y2_before=$(info)
echo "  info before the visuals press: $y2_before"
case "$y2_before" in
    *"colors FF0000/FFFFFF, break shrink"*) ;;
    *) fail "the default colours readback is '$y2_before'" ;;
esac
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || fail "cannot aim at the stone for the visuals leg"
ctl wait 2 >/dev/null
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
y2_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item: $y2_use"
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not open for the visuals leg"
# The Visuals button [140, 44, 72, 14] opens the colours page.
y2_press=$(ctl click-at 176 51 2>&1 | tr -d '\n' | cut -c1-200)
echo "  visuals press click-at 176,51: $y2_press"
ctl wait 8 >/dev/null
# Raise the outer green slider [16, 48, 70, 8] from its left end to its right
# end (green 0 -> 255: pure red becomes yellow), then drag the outer red slider
# [16, 34, 70, 8] from its right end to its left end (red 255 -> 0: yellow
# becomes pure green).
y2_green_drag=$(ctl drag-at 16 52 86 52 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 16,52 -> 86,52 (outer green): $y2_green_drag"
ctl wait 10 >/dev/null
y2_drag=$(ctl drag-at 86 38 16 38 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 86,38 -> 16,38 (outer red): $y2_drag"
ctl wait 10 >/dev/null
y2_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    y2_shot="$(dirname "$MG_SCREENSHOT")/visuals.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    y2_shot="$SHOT_DIR/visuals.png"
fi
if [ -n "$y2_shot" ]; then
    ctl screenshot "$y2_shot" >/dev/null 2>&1 || fail "the visuals page screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
y2_info=$(info)
echo "  info after the outer-red drag: $y2_info"
if [ "$SELFTEST" = 1 ] || [ "$SELFTEST" = visuals ]; then
    echo "(selftest, must fail) asserting the outer colour did NOT change"
    case "$y2_info" in
        *"colors FF0000/FFFFFF, break shrink"*) ;;
        *) fail "the outer colour after the drag is not the inverted FF0000: $y2_info" ;;
    esac
else
    case "$y2_info" in
        *"colors 00FF00/FFFFFF, break shrink"*) ;;
        *) fail "the info line after the outer-red drag is '$y2_info'" ;;
    esac
fi
# The beam draws in the gadget's own colours: the aimed frame has green beam
# pixels and no red ones.
y2_beam=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    y2_beam="$(dirname "$MG_SCREENSHOT")/beamgreen.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    y2_beam="$SHOT_DIR/beamgreen.png"
fi
[ -n "$y2_beam" ] || fail "no screenshot path for the green beam leg (SHOT_DIR/MG_SCREENSHOT unset)"
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
y2_green=0
y2_try=0
while [ "$y2_try" -lt 4 ]; do
    y2_try=$((y2_try + 1))
    ctl wait 10 >/dev/null
    ctl mouse-move 12 4 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl mouse-move -12 -4 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    rm -f "$y2_beam"
    ctl screenshot "$y2_beam" >/dev/null 2>&1 || fail "the green beam screenshot failed (attempt $y2_try)"
    [ -s "$y2_beam" ] || fail "no green beam screenshot was written (attempt $y2_try)"
    y2_line=$(python3 "$PORT/tools/read-beam.py" "$y2_beam" green 2>/dev/null || true)
    y2_green=$(sed -nE 's/.*beam_pixels=([0-9]+).*/\1/p' <<<"$y2_line")
    [ -n "$y2_green" ] || y2_green=0
    echo "  green beam frame $y2_try: $y2_line"
    [ "$y2_green" -gt 0 ] && break
done
[ "$y2_green" -ge 20 ] || fail "green beam pixels: $y2_green, expected at least 20 in the aimed frame"
y2_redline=$(python3 "$PORT/tools/read-beam.py" "$y2_beam" 2>/dev/null || true)
y2_red=$(sed -nE 's/.*beam_pixels=([0-9]+).*/\1/p' <<<"$y2_redline")
echo "  red beam pixels in the same frame: $y2_redline"
[ "$y2_red" = 0 ] || fail "the outer ribbon still counts red: $y2_red (outer colour did not reach the draw)"
# Back to the default colours for the later beam phase.
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
y2_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not reopen for the colour restore"
ctl click-at 176 51 >/dev/null 2>&1 || true
ctl wait 8 >/dev/null
ctl drag-at 16 38 86 38 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
ctl drag-at 86 52 16 52 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
y2_info=$(info)
echo "  info after the colour restore: $y2_info"
case "$y2_info" in
    *"colors FF0000/FFFFFF, break shrink"*) ;;
    *) fail "the colours did not restore to the defaults: $y2_info" ;;
esac
# The break-style button: Shrink -> Fade, read back from the info line.
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
y2_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not reopen for the break-style press"
ctl click-at 176 51 >/dev/null 2>&1 || true
ctl wait 8 >/dev/null
y2_break=$(ctl click-at 66 87 2>&1 | tr -d '\n' | cut -c1-200)
echo "  break-style press click-at 66,87: $y2_break"
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
y2_info=$(info)
echo "  info after the break-style press: $y2_info"
case "$y2_info" in
    *"break fade"*) ;;
    *) fail "the break style did not become fade: $y2_info" ;;
esac
# The fade ghost keeps its size; the shrink ghost scales with the stage. The
# draw trace prints style and scale per drawn ghost.
ctl command "effect give @s minecraft:mining_fatigue 20 0" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:deepslate" >/dev/null
ctl wait 4 >/dev/null
: > /tmp/opencode/mg-beam-trace.log
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
ctl wait 2 >/dev/null
ctl use-item --hold 1.0 >/dev/null 2>&1 &
y2_bg=$!
sleep 0.6
wait $y2_bg 2>/dev/null || true
ctl wait 20 >/dev/null
y2_fade=$(grep mg-ghost /tmp/opencode/mg-beam-trace.log | tail -3 | tr '\n' '|' || true)
echo "  fade ghost draw trace: $y2_fade"
grep -q 'style=Fade scale=1 ' <<<"$y2_fade" || fail "the fade ghost did not draw full-size: $y2_fade"
# Back to shrink and hold again: the same scene now scales with the stage.
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
y2_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not reopen for the shrink restore"
ctl click-at 176 51 >/dev/null 2>&1 || true
ctl wait 8 >/dev/null
ctl click-at 66 87 >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
y2_info=$(info)
echo "  info after the second break-style press: $y2_info"
case "$y2_info" in
    *"break shrink"*) ;;
    *) fail "the break style did not return to shrink: $y2_info" ;;
esac
: > /tmp/opencode/mg-beam-trace.log
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
ctl wait 2 >/dev/null
ctl use-item --hold 1.0 >/dev/null 2>&1 &
y2_bg=$!
sleep 0.6
wait $y2_bg 2>/dev/null || true
ctl wait 20 >/dev/null
y2_shrink=$(grep mg-ghost /tmp/opencode/mg-beam-trace.log | tail -3 | tr '\n' '|' || true)
echo "  shrink ghost draw trace: $y2_shrink"
grep -q 'style=Shrink scale=0\.' <<<"$y2_shrink" || fail "the shrink ghost did not scale with the stage: $y2_shrink"
ctl command "effect clear @s minecraft:mining_fatigue" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:air" >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== S: a creative battery fills the buffer on install =="
# No-battery control first (base capacity, Config maxPower), with a known
# charge so the fill is the install's, not a leftover.
expect_capacity 1000000
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
creative_reply=$(reply_of "mininggadgets upgrade battery_creative" 'Mining Gadget upgrades:')
echo "  upgrade reply: $creative_reply"
[ "$creative_reply" = "Mining Gadget upgrades: battery_creative, per block 0, range 1 of 1." ] \
    || fail "the battery_creative reply is '$creative_reply'"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the buffer was NOT filled"
    expect_energy 10000
else
    expect_energy 2147483647
fi
expect_capacity 2147483647
# Extract restores the base capacity and clamps the full buffer to it
# (upstream's updatedMaxEnergy min-clamp); the phase then re-sets the known
# charge for the later phases.
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
expect_capacity 1000000
expect_energy 1000000
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== R: ghost orphan regrow across a save/reload =="
# The 0.2.16 payload carries the original's canonical state text; this proves
# it across a real save and reload. A wool wall in front takes the press pulse;
# the plane behind it is eight obsidian around one oak_log[axis=x], so the
# countdown (the plane average, ~500 ticks with Mining Fatigue) far outlives the
# save. The world is saved and copied while the ghosts stand, the copy is
# scanned for the ghost payload (so the reload assertion cannot pass
# vacuously), and the relaunched copy's orphan tick regrows every cell - the
# centre back to oak_log[axis=x], read by ctl block. SELFTEST=1 inverts that
# centre-state expectation here.
ctl command "effect give @s minecraft:mining_fatigue 30 0" >/dev/null
for r_y in 101 102 103; do
    for r_z in -1 0 1; do
        ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) $r_y $r_z minecraft:white_wool" >/dev/null
        if [ "$r_y" = 102 ] && [ "$r_z" = 0 ]; then
            ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) $r_y $r_z minecraft:oak_log[axis=x]" >/dev/null
        else
            ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) $r_y $r_z minecraft:obsidian" >/dev/null
        fi
    done
done
ctl wait 4 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
r_ghost=""
r_after=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    r_ghost="$(dirname "$MG_SCREENSHOT")/ghostorphan.png"
    r_after="$(dirname "$MG_SCREENSHOT")/ghostorphanrestored.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    r_ghost="$SHOT_DIR/ghostorphan.png"
    r_after="$SHOT_DIR/ghostorphanrestored.png"
fi
ctl use-item --hold 30 >/dev/null 2>&1 &
r_bg=$!
sleep 5
r_mid=$(ctl blocks $((X0 + 3)) 101 -1 $((X0 + 3)) 103 1)
r_cells=$(jq -r '.counts["mininggadgets:renderblock"] // 0' <<<"$r_mid")
echo "  mid-hold plane census: $(jq -c '.counts' <<<"$r_mid")"
[ "$r_cells" = 9 ] \
    || fail "R: only $r_cells of 9 plane cells stood as ghosts mid-hold (census $(jq -c '.counts' <<<"$r_mid"))"
if [ -n "$r_ghost" ]; then
    rm -f "$r_ghost"
    ctl screenshot "$r_ghost" >/dev/null 2>&1 || fail "the orphan ghost screenshot failed"
    [ -s "$r_ghost" ] || fail "no orphan ghost screenshot was written"
fi
# Save the standing plane and keep that exact world as the reload target: the
# quit path may take the ghosts back, the copy cannot. The game folder is the
# launch's working directory (launch_api: saves/ under the game dir, default the
# working directory), so the world is found under $SCRATCH, not HORIZON_HOME.
ctl save-all >/dev/null
r_world=$(find "$SCRATCH" -maxdepth 6 -type d -name "$WORLD" -path "*/saves/*" 2>/dev/null | head -1)
[ -n "$r_world" ] || fail "cannot find the saved world $WORLD under $SCRATCH"
r_saves=${r_world%/*}
r_orphan="$r_saves/${WORLD}Orphan"
rm -rf "$r_orphan"
cp -a "$r_world" "$r_orphan" \
    || fail "cannot copy the saved world to $r_orphan"
r_saved=$(python3 "$PORT/tools/ghost-saved.py" "$r_orphan" 2>&1) \
    || fail "the saved copy carries no standing ghost payload: $r_saved"
echo "  saved copy scan: $r_saved"
r_oak=$(sed -n 's/.*oak_log_axis_x=\([0-9][0-9]*\).*/\1/p' <<<"$r_saved")
[ "${r_oak:-0}" -ge 1 ] || fail "the saved copy carries no oak_log[axis=x] payload: $r_saved"
# Quit the original and open the copy; the orphan tick regrows from the saved
# payload alone (the in-memory ghost map is empty in the new session).
ctl quit >/dev/null 2>&1 || true
r_gone=0
for _ in $(seq 1 180); do
    if r_state=$(ctl state 2>&1); then
        sleep 1
        continue
    fi
    case "$r_state" in
        *"save is in progress"*) sleep 1 ;;
        *) r_gone=1; break ;;
    esac
done
kill $r_bg 2>/dev/null || true
wait $r_bg 2>/dev/null || true
[ "$r_gone" = 1 ] || fail "the game did not quit for the reload"
launch "${WORLD}Orphan"
ctl wait 40 >/dev/null
r_center=$(block_state $((X0 + 3)) 102 0)
echo "  centre cell after reload: $r_center"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the orphan did NOT regrow the oak log"
    [ "$r_center" != "minecraft:oak_log[axis=x]" ] \
        || fail "orphan regrow: the centre cell reads '$r_center', expected a not-regrown state (selftest inversion; the orphan really regrew)"
else
    [ "$r_center" = "minecraft:oak_log[axis=x]" ] \
        || fail "orphan regrow: the centre cell reads '$r_center', expected minecraft:oak_log[axis=x]"
fi
r_plane=$(ctl blocks $((X0 + 3)) 101 -1 $((X0 + 3)) 103 1)
echo "  plane census after reload: $(jq -c '.counts' <<<"$r_plane")"
[ "$(jq -r '.counts["mininggadgets:renderblock"] // 0' <<<"$r_plane")" = 0 ] \
    || fail "R: a renderblock orphan still stands after the reload"
[ "$(jq -r '.counts["minecraft:oak_log"] // 0' <<<"$r_plane")" = 1 ] \
    || fail "R: the regrown plane has no single oak_log"
[ "$(jq -r '.counts["minecraft:obsidian"] // 0' <<<"$r_plane")" = 8 ] \
    || fail "R: the regrown plane is not the eight obsidian neighbours"
if [ -n "$r_after" ]; then
    ctl screenshot "$r_after" >/dev/null 2>&1 || fail "the restored plane screenshot failed"
    [ -s "$r_after" ] || fail "no restored plane screenshot was written"
fi
if [ -n "$r_ghost" ] && [ -n "$r_after" ]; then
    r_diff=$(python3 "$PORT/tools/read-ghost.py" "$r_ghost" "$r_after" 2>/dev/null || true)
    echo "  orphan frame diff: $r_diff"
    r_pixels=$(sed -n 's/^ghost_diff_pixels=\([0-9][0-9]*\).*/\1/p' <<<"$r_diff")
    [ -n "$r_pixels" ] || fail "the orphan frame diff did not parse: $r_diff"
    [ "$r_pixels" -ge 40 ] || fail "orphan frame: $r_pixels differing pixels, expected at least 40"
fi
# Restore the entry state the next phases expect.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -1 $((X0 + 3)) 103 1 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run kill @e[type=minecraft:item]" >/dev/null
ctl command "effect clear @s minecraft:mining_fatigue" >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== P: whole-plane ghost (nine cells, exact state properties) =="
# The plane is ghosted cell by cell: the wool wall in front breaks on the
# press pulse, then the held countdown covers the whole 3 x 3 deepslate
# plane behind it. Mining Fatigue triples the countdown (the plane average,
# 33 ticks, becomes 101) so it outlives the 1.5 s hold AND the few ticks the
# manually started use keeps accumulating after release; without it a
# 30-tick hold could complete a 33-tick countdown and break the plane. One
# ghost block entity stands per plane cell (one census call), and the
# release restores every cell with its own properties (an axis per row),
# read back per cell from the same census.
ctl command "effect give @s minecraft:mining_fatigue 30 0" >/dev/null
for p_y in 101 102 103; do
    case $((p_y % 3)) in
        2) p_axis=x ;;
        0) p_axis=y ;;
        *) p_axis=z ;;
    esac
    for p_z in -1 0 1; do
        ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) $p_y $p_z minecraft:white_wool" >/dev/null
        ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) $p_y $p_z minecraft:deepslate[axis=$p_axis]" >/dev/null
    done
done
ctl wait 4 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl look-at-block $((X0 + 2)) 102 0 west >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
p_ghost=""
p_ctrl=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    p_ghost="$(dirname "$MG_SCREENSHOT")/ghostplane.png"
    p_ctrl="$(dirname "$MG_SCREENSHOT")/ghostplanecontrol.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    p_ghost="$SHOT_DIR/ghostplane.png"
    p_ctrl="$SHOT_DIR/ghostplanecontrol.png"
fi
ctl use-item --hold 1.5 >/dev/null 2>&1 &
p_bg=$!
sleep 0.6
p_mid=$(ctl blocks $((X0 + 3)) 101 -1 $((X0 + 3)) 103 1)
p_cells=$(jq -r '.counts["mininggadgets:renderblock"] // 0' <<<"$p_mid")
p_left=$(jq -r '.counts["minecraft:deepslate"] // 0' <<<"$p_mid")
echo "  mid-hold plane census: $(jq -c '.counts' <<<"$p_mid")"
if [ -n "$p_ghost" ]; then
    rm -f "$p_ghost"
    ctl screenshot "$p_ghost" >/dev/null 2>&1 || fail "the plane ghost screenshot failed"
    [ -s "$p_ghost" ] || fail "no plane ghost screenshot was written"
fi
wait $p_bg 2>/dev/null || true
# The manually started use keeps ticking a few ticks after release; the lost-use
# path restores the player's ghosts once its freshness window lapses. Wait it out
# before reading the released plane.
ctl wait 20 >/dev/null
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the plane was not ghosted whole"
    [ "$p_cells" -lt 9 ] || fail "plane ghost: $p_cells of 9 cells stood mid-hold, expected fewer (selftest inversion; the whole plane really ghosted)"
else
    [ "$p_cells" = 9 ] || fail "plane ghost: only $p_cells of 9 cells stood mid-hold (census $(jq -c '.counts' <<<"$p_mid"))"
    [ "$p_left" = 0 ] || fail "plane ghost: $p_left deepslate cells were not replaced by a ghost"
fi
# Property-exact release: each row comes back with its own axis.
p_after=$(ctl blocks $((X0 + 3)) 101 -1 $((X0 + 3)) 103 1)
echo "  released plane census: $(jq -c '.counts' <<<"$p_after")"
for p_axis in x y z; do
    p_got=$(jq --arg state "minecraft:deepslate[axis=$p_axis]" '[.blocks[] | select(.[3] == $state)] | length' <<<"$p_after")
    [ "$p_got" = 3 ] \
        || fail "plane release: $p_got cells came back axis=$p_axis, expected 3 (states $(jq -c '[.blocks[][3]]' <<<"$p_after"))"
done
echo "  released plane: 9 of 9 cells property-exact (3 per axis)"
# The countdown has halted and every ghost is back: drop the slow-down so the
# control frame and the later phases run at the ordinary dig speed.
ctl command "effect clear @s minecraft:mining_fatigue" >/dev/null
# The brief's per-cell readback: one restored cell through `ctl block`, its
# canonical text carrying the property the ghost payload carried.
p_one=$(block_state $((X0 + 3)) 102 0)
echo "  ctl block at the middle restored cell: $p_one"
[ "$p_one" = "minecraft:deepslate[axis=y]" ] \
    || fail "the middle cell reads '$p_one', expected minecraft:deepslate[axis=y] (property-exact restore)"
if [ -n "$p_ctrl" ]; then
    ctl screenshot "$p_ctrl" >/dev/null 2>&1 || fail "the plane ghost control screenshot failed"
fi
if [ -n "$p_ghost" ] && [ -n "$p_ctrl" ]; then
    p_diff=$(python3 "$PORT/tools/read-ghost.py" "$p_ghost" "$p_ctrl" 2>/dev/null || true)
    echo "  plane ghost frame diff: $p_diff"
    p_pixels=$(sed -n 's/^ghost_diff_pixels=\([0-9][0-9]*\).*/\1/p' <<<"$p_diff")
    [ -n "$p_pixels" ] || fail "the plane ghost frame diff did not parse: $p_diff"
    [ "$p_pixels" -ge 40 ] || fail "plane ghost frame: $p_pixels differing pixels, expected at least 40"
fi
# The draw parsed the payload's canonical text back into the exact
# properties: the trace names what each ghost drew.
p_props=$(grep mg-ghost /tmp/opencode/mg-beam-trace.log 2>/dev/null | grep -o 'props=\[[^]]*\]' | sort -u | tr '\n' ' ' || true)
echo "  ghost draw props seen: $p_props"
for p_axis in x y z; do
    case "$p_props" in
        *"axis\", \"$p_axis"*) ;;
        *) fail "the ghost draw never saw axis=$p_axis: $p_props" ;;
    esac
done
# Clear the walls and the entry state the later phases expect.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -1 $((X0 + 3)) 103 1 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run kill @e[type=minecraft:item]" >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== P2: freeze-delay slider drives the ghost idle sweep =="
# The sweep is the ghost's backstop: a ghost no gadget touches for its idle
# timeout regrows, and that timeout is the freeze delay the touching gadget
# carried (ten ticks when unset). The settings screen's freeze slider is
# proven by timing an abandoned ghost: the plane ghosts mid-hold, the held
# gadget is replaced by a stick (the use stops without the mod's release hook,
# so nothing takes the ghosts back), and the ticks until the sweep regrows
# them are counted on ctl state's tick clock. The control leg runs first with
# no drag (the ten-tick default); the dragged leg runs on a second plane at
# the 2-tick step. SELFTEST=P2 inverts the dragged wait and FAILs naming the
# observed tick count.
ctl command "effect give @s minecraft:mining_fatigue 60 0" >/dev/null
p2_slider_shot=""
p2_control_shot=""
p2_dragged_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    p2_dir=$(dirname "$MG_SCREENSHOT")
    p2_slider_shot="$p2_dir/freezeslider.png"
    p2_control_shot="$p2_dir/freezectl.png"
    p2_dragged_shot="$p2_dir/freezedrag.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    p2_slider_shot="$SHOT_DIR/freezeslider.png"
    p2_control_shot="$SHOT_DIR/freezectl.png"
    p2_dragged_shot="$SHOT_DIR/freezedrag.png"
fi
p2_ticks_now() { ctl state | jq -r '.ticks'; }
p2_ghosts() { # p2_ghosts PLANE_X
    ctl blocks "$1" 101 -1 "$1" 103 1 | jq -r '.counts["mininggadgets:renderblock"] // 0'
}
p2_wait=0
p2_leg() { # p2_leg PLANE_X SHOT
    local x=$1 shot=$2 y z axis bg standing waited t0 t1 full
    for y in 101 102 103; do
        case $((y % 3)) in
            2) axis=x ;;
            0) axis=y ;;
            *) axis=z ;;
        esac
        for z in -1 0 1; do
            ctl command "execute in minecraft:the_end run setblock $((x - 1)) $y $z minecraft:white_wool" >/dev/null
            ctl command "execute in minecraft:the_end run setblock $x $y $z minecraft:deepslate[axis=$axis]" >/dev/null
        done
    done
    ctl wait 4 >/dev/null
    ctl look-at-block $((x - 1)) 102 0 west >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl use-item --hold 6 >/dev/null 2>&1 &
    bg=$!
    # Wait for the whole plane to stand at one moment: a short freeze delay can
    # regrow a ghost between two use repeats, so one read is not enough.
    full=0
    for _ in $(seq 1 16); do
        standing=$(p2_ghosts "$x")
        if [ "$standing" = 9 ]; then
            full=1
            break
        fi
        sleep 0.25
    done
    echo "  mid-hold plane census at x=$x: $standing ghost(s)"
    t0=$(p2_ticks_now) || fail "P2: the tick clock read before the abandon failed"
    [ "$full" = 1 ] || fail "the plane did not ghost whole before the abandon ($standing of 9 cells)"
    if [ -n "$shot" ]; then
        rm -f "$shot"
        ctl screenshot "$shot" >/dev/null 2>&1 || fail "the abandoned ghost screenshot failed"
    fi
    ctl command "item replace entity @s weapon.mainhand with minecraft:stick" >/dev/null
    # The hold's task would refuse `ctl wait` (a blocking action); stop it. The
    # release meets the swapped hand, so the mod's release hook never runs and
    # the ghosts stay standing for the sweep.
    ctl stop >/dev/null 2>&1 || true
    wait $bg 2>/dev/null || true
    waited=0
    standing=9
    while [ "$standing" -gt 0 ] && [ "$waited" -lt 40 ]; do
        ctl wait 1 >/dev/null
        waited=$((waited + 1))
        standing=$(p2_ghosts "$x")
    done
    t1=$(p2_ticks_now) || fail "P2: the tick clock read after the regrow failed"
    p2_wait=$((t1 - t0))
    echo "  abandoned ghost regrew after $p2_wait tick(s) ($waited poll(s), $standing cell(s) left)"
    # Clear this leg's walls so the next leg's aim is not occluded by them.
    ctl command "execute in minecraft:the_end run fill $((x - 1)) 101 -1 $x 103 1 minecraft:air" >/dev/null
}
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
p2_leg $((X0 + 3)) "$p2_control_shot"
p2_control=$p2_wait
if [ "$p2_control" -lt 8 ] || [ "$p2_control" -gt 18 ]; then
    fail "no-drag control: the abandoned ghost waited $p2_control tick(s), expected the ten-tick default window (8..18)"
fi
# Restore the gadget the swap took, open the settings screen and drag the
# freeze slider to the 2-tick step.
ctl command "item replace entity @s weapon.mainhand with mininggadgets:mininggadget" >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl key shift down >/dev/null
ctl wait 4 >/dev/null
p2_use=$(ctl use-item 2>&1 | tr -d '\n' | cut -c1-200) || true
ctl key shift up >/dev/null
echo "  sneak use-item (settings): $p2_use"
ctl wait 10 >/dev/null
[ "$(ctl state | jq -r '.screen // ""')" = "mod" ] || fail "the settings screen did not open for the freeze slider"
p2_drag=$(ctl drag-at 130 97 40 97 2>&1 | tr -d '\n' | cut -c1-200)
echo "  drag-at 130,97 -> 40,97: $p2_drag"
ctl wait 10 >/dev/null
if [ -n "$p2_slider_shot" ]; then
    rm -f "$p2_slider_shot"
    ctl screenshot "$p2_slider_shot" >/dev/null 2>&1 || fail "the freeze-slider screenshot failed"
fi
ctl key esc tap >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
p2_leg $((X0 + 5)) "$p2_dragged_shot"
p2_dragged=$p2_wait
if [ "$SELFTEST" = P2 ]; then
    echo "(selftest: must fail) asserting the abandoned ghost did NOT wait the slider's shortened count"
    [ $((p2_control - p2_dragged)) -lt 3 ] || fail "freeze slider: the abandoned ghost waited $p2_dragged tick(s) after the 2-step drag, $((p2_control - p2_dragged)) short of the control's $p2_control (selftest inversion; the slider really shortened the idle timeout)"
else
    [ "$p2_dragged" -le 8 ] || fail "freeze slider: the abandoned ghost waited $p2_dragged tick(s), expected at most eight with the slider at 2"
    [ $((p2_control - p2_dragged)) -ge 3 ] || fail "the freeze slider made no difference: control $p2_control tick(s), dragged $p2_dragged tick(s)"
fi
# Leave the entry state the later phases expect.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 101 -1 $((X0 + 6)) 103 1 minecraft:air" >/dev/null
ctl command "effect clear @s minecraft:mining_fatigue" >/dev/null
ctl command "item replace entity @s weapon.mainhand with mininggadgets:mininggadget" >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets range 1"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== Q: renderblock ghost over the held countdown =="
# While a countdown runs on the aimed cell it is a mininggadgets:renderblock
# ghost carrying the original block, and the release puts the original back
# without paying anything further. A wool block in front is the press
# pulse's; the obsidian behind is the countdown (187 ticks, longer than the
# 6 s hold), so the ghost is read and framed mid-hold.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:white_wool" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) 101 0 minecraft:obsidian" >/dev/null
# Bedrock under the ray: after the wool breaks the downward pick would
# otherwise walk the arena floor during the hold (the X phase's lesson).
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 100 0 minecraft:bedrock" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) 100 0 minecraft:bedrock" >/dev/null
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl look-at $((X0 + 2)) 101.9 0.5 >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
q_ghost=""
q_ctrl=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    q_ghost="$(dirname "$MG_SCREENSHOT")/ghost.png"
    q_ctrl="$(dirname "$MG_SCREENSHOT")/ghostcontrol.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    q_ghost="$SHOT_DIR/ghost.png"
    q_ctrl="$SHOT_DIR/ghostcontrol.png"
fi
ctl use-item --hold 6 >/dev/null 2>&1 &
q_bg=$!
sleep 4
q_cell=$(block_name $((X0 + 3)) 101 0)
# `/data get block` refuses a mod block entity at this pin ("The target block
# is not a block entity", run 50156940226), so the ghost's payload is proven
# by what it draws (the read-open frame) and by its own trace line.
echo "  mid-hold cell: $q_cell"
if [ -n "$q_ghost" ]; then
    rm -f "$q_ghost"
    ctl screenshot "$q_ghost" >/dev/null 2>&1 || fail "the ghost screenshot failed"
    [ -s "$q_ghost" ] || fail "no ghost screenshot was written"
fi
echo "  ghost trace: $(grep mg-ghost /tmp/opencode/mg-beam-trace.log 2>/dev/null | tail -4 | tr '\n' '|' || true)"
wait $q_bg 2>/dev/null || true
ctl wait 10 >/dev/null
q_after=$(block_name $((X0 + 3)) 101 0)
echo "  after release: $q_after"
if [ -n "$q_ctrl" ]; then
    ctl screenshot "$q_ctrl" >/dev/null 2>&1 || fail "the ghost control screenshot failed"
fi
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the mid-hold cell is NOT the ghost"
    [ "$q_cell" != "mininggadgets:renderblock" ] \
        || fail "mid-hold cell reads $q_cell, expected a not-ghost (selftest inversion; the ghost really stood)"
else
    [ "$q_cell" = "mininggadgets:renderblock" ] \
        || fail "mid-hold cell is '$q_cell', expected mininggadgets:renderblock (the ghost)"
fi
[ "$q_after" = "minecraft:obsidian" ] \
    || fail "release left '$q_after' at the ghost cell, expected minecraft:obsidian"
if [ -n "$q_ghost" ] && [ -n "$q_ctrl" ]; then
    q_diff=$(python3 "$PORT/tools/read-ghost.py" "$q_ghost" "$q_ctrl" 2>/dev/null || true)
    echo "  ghost frame diff: $q_diff"
    q_pixels=$(sed -n 's/^ghost_diff_pixels=\([0-9][0-9]*\).*/\1/p' <<<"$q_diff")
    [ -n "$q_pixels" ] || fail "the ghost frame diff did not parse: $q_diff"
    if [ "$SELFTEST" = 1 ]; then
        q_min=0
    else
        q_min=40
    fi
    [ "$q_pixels" -ge "$q_min" ] \
        || fail "ghost frame: $q_pixels differing pixels, expected at least $q_min"
fi
expect_energy 9800
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble

echo "== X: held use (pulse break, countdown continuation, release pays nothing) =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) 101 0 minecraft:obsidian" >/dev/null
# Bedrock seals under the ray: after the near stone breaks, the downward
# pick would otherwise walk the floor row stone by stone during a hold
# (measured -800 FE in a 2s hold, run 49609542926).
for x in 202 203 204; do
    ctl command "execute in minecraft:the_end run setblock $x 100 0 minecraft:bedrock" >/dev/null
done
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl look-at 202 101.9 0.5 >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
# Hold 2s: the press pulse breaks the near stone (-200); the obsidian
# behind it accumulates ~40 of its 187 countdown ticks, then release.
ctl use-item --hold 2 >/dev/null 2>&1 &
x_bg=$!
wait $x_bg 2>/dev/null || true
ctl wait 10 >/dev/null
echo "  dig trace (release leg): $(grep mg-dig /tmp/opencode/mg-beam-trace.log 2>/dev/null | head -50 | tr '\n' '|' || true)"
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] \
    || fail "held-use press broke nothing (near cell is '$(block_name $((X0 + 2)) 101 0)')"
[ "$(block_name $((X0 + 3)) 101 0)" = "minecraft:obsidian" ] \
    || fail "release mid-countdown: obsidian cell is '$(block_name $((X0 + 3)) 101 0)', expected minecraft:obsidian"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the release buffer at the inverted value)"
    x_expect_buffer=9700
else
    x_expect_buffer=9800
fi
expect_energy $x_expect_buffer
echo "  release mid-countdown: obsidian intact, buffer asserted $x_expect_buffer (only the pulse paid)"
clear_cobble
# Continuation: far stone behind a fresh near OBSIDIAN. The press
# pulse breaks the obsidian (-200, 187-tick cooldown); the far stone's
# 5-tick countdown completes long before, its dig fires are refused
# by that cooldown until it expires (~tick 187), and the next dig
# fire breaks it (-200 more). A 12s hold covers the whole sequence;
# without the continuation the far stone would still stand. (Stone
# behind stone was tried first: pulse/dig ordering there produced
# ambiguous single-charge outcomes across runs 49609542926-49636329507.)
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:obsidian" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl look-at 202 101.9 0.5 >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl use-item --hold 12 >/dev/null 2>&1 &
x_bg=$!
wait $x_bg 2>/dev/null || true
ctl wait 10 >/dev/null
echo "  dig fires (all legs): $(grep 'fire=true' /tmp/opencode/mg-beam-trace.log 2>/dev/null | tr '\n' '|' || true)"
echo "  near cell after continuation hold: $(block_name $((X0 + 2)) 101 0)"
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] \
    || fail "continuation hold: near obsidian cell is '$(block_name $((X0 + 2)) 101 0)', expected minecraft:air"
[ "$(block_name $((X0 + 3)) 101 0)" = "minecraft:air" ] \
    || fail "continuation hold: far stone cell is '$(block_name $((X0 + 3)) 101 0)', expected minecraft:air"
expect_energy 9600
echo "  continuation hold: far stone broken after cooldown+countdown, buffer 9600"
clear_cobble
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== W: laser beam (hold-to-draw render, then the 200 FE break) =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl give minecraft:stone 1 >/dev/null
ctl wait 6 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
w_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    w_shot="$(dirname "$MG_SCREENSHOT")/beam.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    w_shot="$SHOT_DIR/beam.png"
fi
w_count=0
if [ -n "$w_shot" ]; then
    # Aim-only capture (the 0.2.13 proven loop): the beam gates on
    # held+aimed; gating on the client in-use state was measured dead
    # under the harness's serialized hold (run 49637684562 trace:
    # held=false in every sample during a background hold).
    w_try=0
    while [ "$w_try" -lt 6 ]; do
        w_try=$((w_try + 1))
        ctl wait 10 >/dev/null
        ctl mouse-move 12 4 >/dev/null 2>&1 || true
        ctl wait 4 >/dev/null
        ctl mouse-move -12 -4 >/dev/null 2>&1 || true
        ctl wait 4 >/dev/null
        rm -f "$w_shot"
        ctl screenshot "$w_shot" >/dev/null 2>&1 || fail "beam screenshot failed (attempt $w_try)"
        [ -s "$w_shot" ] || fail "no beam screenshot was written (attempt $w_try)"
        w_line=$(python3 "$PORT/tools/read-beam.py" "$w_shot" 2>/dev/null || true)
        w_count=$(sed -nE 's/.*beam_pixels=([0-9]+).*/\1/p' <<<"$w_line")
        [ -n "$w_count" ] || w_count=0
        echo "  beam frame $w_try: $w_line"
        if [ "$w_count" -gt 0 ]; then
            break
        fi
    done
    echo "  beam pixels in aimed frame: $w_count (attempts $w_try/6)"
    echo "  beam trace (tail): $(tail -5 /tmp/opencode/mg-beam-trace.log 2>/dev/null | tr '\n' '|')"
fi
if [ "$SELFTEST" = 1 ]; then
    [ "$w_count" = 0 ] || fail "beam pixels: $w_count red pixels in the aimed frame, expected 0 (selftest inversion; the beam really drew)"
    fail "beam pixels: 0, expected at least 20 (selftest inversion passed vacuously - no beam drew)"
fi
[ -n "$w_shot" ] || fail "no screenshot path for the beam leg (SHOT_DIR/MG_SCREENSHOT unset)"
[ "$w_count" -ge 20 ] || fail "beam pixels: $w_count, expected at least 20 red beam pixels in the aimed frame"
# Control: same aim with stone in hand (no use) draws no beam.
ctl select minecraft:stone >/dev/null
ctl wait 4 >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
ctl look-at-block $((X0 + 2)) 101 0 west >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
w_ctrl=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    w_ctrl="$(dirname "$MG_SCREENSHOT")/beamcontrol.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    w_ctrl="$SHOT_DIR/beamcontrol.png"
fi
ctl screenshot "$w_ctrl" >/dev/null 2>&1 || fail "beam control screenshot failed"
w_line=$(python3 "$PORT/tools/read-beam.py" "$w_ctrl" 2>/dev/null || true)
w_ctrl_count=$(sed -nE 's/.*beam_pixels=([0-9]+).*/\1/p' <<<"$w_line")
echo "  beam control (stone held, no use): $w_line"
[ "$w_ctrl_count" = 0 ] || fail "beam control: $w_ctrl_count red pixels with stone held, expected 0"
# The break itself: fresh stone, gadget selected, pulse fire, 200 FE.
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] \
    || fail "the beam-leg shot broke nothing (cell is '$(block_name $((X0 + 2)) 101 0)')"
expect_energy 9800
echo "  beam-leg break: cell air at 200 FE (buffer 9800)"
clear_cobble
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== V: settings controls (Size cycle + upgrade toggle squares) =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 mininggadgets:modificationtable" >/dev/null
ctl give mininggadgets:upgrade_size_1 1 >/dev/null
ctl give mininggadgets:upgrade_fortune_1 1 >/dev/null
ctl give minecraft:stone 1 >/dev/null
ctl wait 6 >/dev/null
open_table_menu $((X0 + 2)) 101 3
v_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length' 2>/dev/null || echo 0)
[ "$v_slots" = 31 ] || fail "the table menu shows $v_slots container slots, expected 31"
echo "  menu open: $v_slots container slots"
v_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$v_src" ] || fail "the gadget is not in the inventory slots"
ctl click-slot "$v_src" >/dev/null || fail "cannot pick up the gadget from slot $v_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300"
ctl wait 10 >/dev/null
v_card=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:upgrade_size_1") | .slot] | .[0] // ""')
[ -n "$v_card" ] || fail "the size_1 card is not in the inventory slots"
v_click=$(ctl click-slot "$v_card" shift 2>&1 | tr -d '\n' | cut -c1-200)
echo "  shift-click size_1 slot $v_card: $v_click"
ctl wait 8 >/dev/null
[ "$(card_count mininggadgets:upgrade_size_1)" = 0 ] \
    || fail "shift-click insert left $(card_count mininggadgets:upgrade_size_1) size_1 cards, expected 0 (consumed)"
v_ui=$(ctl ui)
v_w=$(jq -r '.gui_size[0] | floor' <<<"$v_ui")
v_h=$(jq -r '.gui_size[1] | floor' <<<"$v_ui")
case "$v_w$v_h" in ''|*[!0-9]*) fail "no GUI size to place the settings presses: $v_ui" ;; esac
v_gox=$(( (v_w - 176) / 2 ))
v_goy=$(( (v_h - 278) / 2 ))
# Size button (panel point 88,172): range 1 -> 3, no range command sent.
v_press=$(ctl click-at $((v_gox + 88)) $((v_goy + 172)) 2>&1 | tr -d '\n' | cut -c1-200)
echo "  size button click-at $((v_gox + 88)),$((v_goy + 172)): $v_press"
ctl wait 10 >/dev/null
v_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    v_shot="$(dirname "$MG_SCREENSHOT")/settings.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    v_shot="$SHOT_DIR/settings.png"
fi
if [ -n "$v_shot" ]; then
    ctl screenshot "$v_shot" >/dev/null 2>&1 || fail "the settings screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
# Take the gadget out and read the screen-set range back (info only).
open_table_menu $((X0 + 2)) 101 3
ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300"
ctl wait 2 >/dev/null
v_empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
[ -n "$v_empty" ] || fail "no empty inventory slot to deposit the gadget into"
ctl click-slot "$v_empty" >/dev/null || fail "cannot deposit the gadget into slot $v_empty"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
v_info=$(info)
echo "  info after settings Size press: $v_info"
case "$v_info" in
    *"range 3 of 3, upgrades size_1,"*) ;;
    *) fail "the info line after the Size press is '$v_info'" ;;
esac
# 3x3 shot at range 3 (phase D's wall): 9 blocks at 200 FE = 1800.
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 100 -1 $((X0 + 2)) 102 1 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
clear_cobble
fire_at $((X0 + 2)) 101 0
v_air=0
for v_y in 100 101 102; do
    for v_z in -1 0 1; do
        [ "$(block_name $((X0 + 2)) "$v_y" "$v_z")" = "minecraft:air" ] && v_air=$((v_air + 1))
    done
done
[ "$v_air" = 9 ] || fail "settings shot: only $v_air of the 3 x 3 face became air"
[ "$(cobble)" = 9 ] || fail "settings shot: $(cobble) cobblestone, expected 9"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the settings-shot buffer at the inverted value)"
    v_expect_buffer=8100
else
    v_expect_buffer=8200
fi
expect_energy $v_expect_buffer
echo "  settings 3x3 shot: 9 air, 9 cobblestone, buffer asserted $v_expect_buffer"
clear_cobble
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
# Wrap differential: Size press at max wraps range back to 1.
open_table_menu $((X0 + 2)) 101 3
v_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$v_src" ] || fail "the gadget is not in the inventory slots for the wrap leg"
ctl click-slot "$v_src" >/dev/null || fail "cannot pick up the gadget from slot $v_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300 for the wrap leg"
ctl wait 10 >/dev/null
v_press=$(ctl click-at $((v_gox + 88)) $((v_goy + 172)) 2>&1 | tr -d '\n' | cut -c1-200)
echo "  size wrap press click-at $((v_gox + 88)),$((v_goy + 172)): $v_press"
ctl wait 10 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300 after wrap"
ctl wait 2 >/dev/null
v_empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
[ -n "$v_empty" ] || fail "no empty inventory slot to deposit the gadget into after wrap"
ctl click-slot "$v_empty" >/dev/null || fail "cannot deposit the gadget into slot $v_empty after wrap"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
v_info=$(info)
echo "  info after Size wrap: $v_info"
case "$v_info" in
    *"range 1 of 3, upgrades size_1,"*) ;;
    *) fail "the info line after the Size wrap is '$v_info'" ;;
esac
# Upgrade toggle square: install fortune_1 by shift-click, press its
# square (panel point 27,120) off, read back switched off at base price.
open_table_menu $((X0 + 2)) 101 3
v_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$v_src" ] || fail "the gadget is not in the inventory slots for the toggle leg"
ctl click-slot "$v_src" >/dev/null || fail "cannot pick up the gadget from slot $v_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300 for the toggle leg"
ctl wait 10 >/dev/null
v_card=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:upgrade_fortune_1") | .slot] | .[0] // ""')
[ -n "$v_card" ] || fail "the fortune_1 card is not in the inventory slots"
v_click=$(ctl click-slot "$v_card" shift 2>&1 | tr -d '\n' | cut -c1-200)
echo "  shift-click fortune_1 slot $v_card: $v_click"
ctl wait 8 >/dev/null
v_press=$(ctl click-at $((v_gox + 27)) $((v_goy + 120)) 2>&1 | tr -d '\n' | cut -c1-200)
echo "  fortune_1 square click-at $((v_gox + 27)),$((v_goy + 120)): $v_press"
ctl wait 10 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300 after toggle"
ctl wait 2 >/dev/null
v_empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
[ -n "$v_empty" ] || fail "no empty inventory slot to deposit the gadget into after toggle"
ctl click-slot "$v_empty" >/dev/null || fail "cannot deposit the gadget into slot $v_empty after toggle"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
v_info=$(info)
echo "  info after fortune square toggle: $v_info"
case "$v_info" in
    *"per block 200, range 1 of 3, upgrades size_1, fortune_1 (off)"*) ;;
    *) fail "the info line after the square toggle is '$v_info'" ;;
esac
# Restore the entry state the later phases expect.
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== U: filter screen (ghost cobblestone + mode toggle, then clear) =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 mininggadgets:modificationtable" >/dev/null
ctl give minecraft:cobblestone 1 >/dev/null
ctl give minecraft:stone 1 >/dev/null
ctl wait 6 >/dev/null
open_table_menu $((X0 + 2)) 101 3 minecraft:cobblestone
u_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length' 2>/dev/null || echo 0)
[ "$u_slots" = 31 ] || fail "the table menu shows $u_slots container slots, expected 31 (gadget + 30 ghosts)"
echo "  menu open: $u_slots container slots"
u_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$u_src" ] || fail "the gadget is not in the inventory slots"
ctl click-slot "$u_src" >/dev/null || fail "cannot pick up the gadget from slot $u_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300"
ctl wait 10 >/dev/null
u_gadget=$(ctl screen | jq -r '[.slots[] | select(.slot == 300) | .item] | .[0] // "none"')
[ "$u_gadget" = "mininggadgets:mininggadget" ] \
    || fail "table slot 300 holds '$u_gadget', expected mininggadgets:mininggadget"
u_cob=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "minecraft:cobblestone") | .slot] | .[0] // ""')
[ -n "$u_cob" ] || fail "the cobblestone is not in the inventory slots"
u_pick=$(ctl click-slot "$u_cob" 2>&1 | tr -d '\n' | cut -c1-200)
echo "  cobble pickup slot $u_cob: $u_pick"
ctl wait 2 >/dev/null
echo "  carried after pickup: $(ctl screen | jq -c '.carried // .cursor // "?"')"
u_place=$(ctl click-slot 301 2>&1 | tr -d '\n' | cut -c1-200)
echo "  ghost place slot 301: $u_place"
echo "  carried after place: $(ctl screen | jq -c '.carried // .cursor // "?"')"
ctl wait 2 >/dev/null
echo "  ghost immediate: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300) | {slot, item}]')"
ctl wait 10 >/dev/null
u_ghost=$(ctl screen | jq -r '[.slots[] | select(.slot == 301) | .item] | .[0] // "none"')
if [ "$u_ghost" != "minecraft:cobblestone" ]; then
    echo "  container slots at assert: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300) | {slot, item}]')"
    fail "ghost slot 301 holds '$u_ghost', expected minecraft:cobblestone"
fi
echo "  ghost slot 301: $u_ghost"
# Mode toggle button (panel point 138,120): whitelist -> blacklist.
u_ui=$(ctl ui)
u_w=$(jq -r '.gui_size[0] | floor' <<<"$u_ui")
u_h=$(jq -r '.gui_size[1] | floor' <<<"$u_ui")
case "$u_w$u_h" in ''|*[!0-9]*) fail "no GUI size to place the mode button press: $u_ui" ;; esac
u_gox=$(( (u_w - 176) / 2 ))
u_goy=$(( (u_h - 278) / 2 ))
u_press=$(ctl click-at $((u_gox + 138)) $((u_goy + 154)) 2>&1 | tr -d '\n' | cut -c1-300)
echo "  mode button click-at $((u_gox + 138)),$((u_goy + 154)): $u_press"
ctl wait 20 >/dev/null
u_shot=""
if [ -n "${MG_SCREENSHOT:-}" ]; then
    u_shot="$(dirname "$MG_SCREENSHOT")/filterscreen.png"
elif [ -n "${SHOT_DIR:-}" ]; then
    u_shot="$SHOT_DIR/filterscreen.png"
fi
if [ -n "$u_shot" ]; then
    ctl screenshot "$u_shot" >/dev/null 2>&1 || fail "the filter screen screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
fi
ctl close >/dev/null 2>&1 || true
ctl wait 20 >/dev/null
# Take the gadget back out and read its component back through the command.
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
open_table_menu $((X0 + 2)) 101 3
ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300"
ctl wait 2 >/dev/null
u_empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
[ -n "$u_empty" ] || fail "no empty inventory slot to deposit the gadget into"
ctl click-slot "$u_empty" >/dev/null || fail "cannot deposit the gadget into slot $u_empty"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
u_reply=$(reply_of "mininggadgets filter list" 'Mining Gadget filters:')
echo "  filter list after screen edit: $u_reply"
[ "$u_reply" = "Mining Gadget filters: minecraft:cobblestone, mode blacklist." ] \
    || fail "the screen-set filter readback is '$u_reply'"
u_reply=$(reply_of "mininggadgets upgrade void_junk" 'Mining Gadget upgrades:')
echo "  upgrade reply: $u_reply"
[ "$u_reply" = "Mining Gadget upgrades: void_junk, per block 210, range 1 of 1." ] \
    || fail "the void_junk reply is '$u_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the screen-voided shot broke nothing"
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
u_ground=$(ground_cobble); u_held=$(held_cobble)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the screen-voided drop reached the ground)"
    u_expect_ground=1
else
    u_expect_ground=0
fi
[ "$u_ground" = "$u_expect_ground" ] \
    || fail "screen void: $u_ground cobblestone on the ground, expected $u_expect_ground"
[ "$u_held" = 0 ] || fail "screen void: $u_held cobblestone in the inventory, expected 0"
echo "  screen-blacklisted void: ground cobblestone $u_ground, inventory cobblestone $u_held, block air"
expect_energy 9790
# Screen-clear: gadget back in slot 0, Clear button, component empties;
# the same void shot then drops normally (empty filters allow upstream).
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
open_table_menu $((X0 + 2)) 101 3
u_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$u_src" ] || fail "the gadget is not in the inventory slots for the clear leg"
ctl click-slot "$u_src" >/dev/null || fail "cannot pick up the gadget from slot $u_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300 for the clear leg"
ctl wait 10 >/dev/null
u_press=$(ctl click-at $((u_gox + 38)) $((u_goy + 154)) 2>&1 | tr -d '\n' | cut -c1-300)
echo "  clear button click-at $((u_gox + 38)),$((u_goy + 154)): $u_press"
ctl wait 20 >/dev/null
u_ghost=$(ctl screen | jq -r '[.slots[] | select(.slot == 301) | .item] | .[0] // "none"')
[ "$u_ghost" = "none" ] || fail "after clear ghost slot 301 holds '$u_ghost', expected none"
ctl click-slot 300 >/dev/null || fail "cannot pick the gadget up from table slot 300 after clear"
ctl wait 2 >/dev/null
u_empty=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and (.item == null)) | .slot] | .[0] // ""')
[ -n "$u_empty" ] || fail "no empty inventory slot to deposit the gadget into after clear"
ctl click-slot "$u_empty" >/dev/null || fail "cannot deposit the gadget into slot $u_empty after clear"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
ctl select mininggadgets:mininggadget >/dev/null
ctl wait 4 >/dev/null
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
u_reply=$(reply_of "mininggadgets filter list" 'Mining Gadget filters:')
echo "  filter list after screen clear: $u_reply"
[ "$u_reply" = "Mining Gadget filters: empty, mode blacklist." ] \
    || fail "the screen-cleared filter readback is '$u_reply'"
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the post-clear shot broke nothing"
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
u_ground=$(ground_cobble); u_held=$(held_cobble)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
[ "$u_ground" = 1 ] || fail "post-clear: $u_ground cobblestone on the ground, expected 1 (drops restored)"
[ "$u_held" = 0 ] || fail "post-clear: $u_held cobblestone in the inventory, expected 0"
echo "  after screen clear: ground cobblestone $u_ground (drops restored)"
expect_energy 9790
# Restore the entry state phase K expects: no upgrades, empty filters,
# whitelist mode, full buffer, no cobble held.
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
clear_cobble
u_reply=$(reply_of "mininggadgets filter whitelist" 'filter mode:')
[ "$u_reply" = "Mining Gadget filter mode: whitelist (0 filters)." ] \
    || fail "the mode restore reply is '$u_reply'"
u_reply=$(reply_of "mininggadgets filter list" 'Mining Gadget filters:')
[ "$u_reply" = "Mining Gadget filters: empty, mode whitelist." ] \
    || fail "the restored filter readback is '$u_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== T: modification table menu (slot0 gadget, shift-click insert, per-card extract) =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 mininggadgets:modificationtable" >/dev/null
ctl wait 4 >/dev/null
ctl give mininggadgets:upgrade_fortune_1 1 >/dev/null
ctl give mininggadgets:upgrade_magnet 1 >/dev/null
ctl give minecraft:stone 1 >/dev/null
ctl wait 6 >/dev/null
open_table_menu $((X0 + 2)) 101 3
t_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length' 2>/dev/null || echo 0)
[ "$t_slots" = 31 ] || fail "the table menu shows $t_slots container slots, expected 31"
echo "  menu open: $t_slots container slot"
t_src=$(ctl screen | jq -r '[.slots[] | select(.slot < 36 and .item == "mininggadgets:mininggadget") | .slot] | .[0] // ""')
[ -n "$t_src" ] || fail "the gadget is not in the inventory slots"
ctl click-slot "$t_src" >/dev/null || fail "cannot pick up the gadget from slot $t_src"
ctl wait 2 >/dev/null
ctl click-slot 300 >/dev/null || fail "cannot place the gadget into table slot 300"
ctl wait 4 >/dev/null
t_gadget=$(ctl screen | jq -r '[.slots[] | select(.slot == 300) | .item] | .[0] // "none"')
[ "$t_gadget" = "mininggadgets:mininggadget" ] \
    || fail "table slot 300 holds '$t_gadget', expected mininggadgets:mininggadget"
echo "  slot 300: $t_gadget"
# Insert fortune_1 first, then magnet: the magnet is the most recent card,
# so extracting the selected fortune_1 proves the selection over the
# no-selection "most recent" rule.
for t_id in mininggadgets:upgrade_fortune_1 mininggadgets:upgrade_magnet; do
    t_card=$(ctl screen | jq -r --arg c "$t_id" '[.slots[] | select(.slot < 36 and .item == $c) | .slot] | .[0] // ""')
    [ -n "$t_card" ] || fail "the $t_id card is not in the inventory slots"
    t_click=$(ctl click-slot "$t_card" shift 2>&1 | tr -d '\n' | cut -c1-300)
    echo "  shift-click $t_id slot $t_card: $t_click"
    ctl wait 8 >/dev/null
done
echo "  after shift-clicks: fortune $(card_count mininggadgets:upgrade_fortune_1), magnet $(card_count mininggadgets:upgrade_magnet), slot300=$(ctl screen | jq -r '[.slots[] | select(.slot == 300) | .item] | .[0] // "none"')"
[ "$(card_count mininggadgets:upgrade_fortune_1)" = 0 ] \
    || fail "shift-click insert left $(card_count mininggadgets:upgrade_fortune_1) fortune_1 cards, expected 0 (consumed)"
[ "$(card_count mininggadgets:upgrade_magnet)" = 0 ] \
    || fail "shift-click insert left $(card_count mininggadgets:upgrade_magnet) magnet cards, expected 0 (consumed)"
t_ui=$(ctl ui)
t_w=$(jq -r '.gui_size[0] | floor' <<<"$t_ui")
t_h=$(jq -r '.gui_size[1] | floor' <<<"$t_ui")
case "$t_w$t_h" in ''|*[!0-9]*) fail "no GUI size to place the table presses: $t_ui" ;; esac
t_gox=$(( (t_w - 176) / 2 ))
t_goy=$(( (t_h - 278) / 2 ))
# Select the fortune_1 card (card square 1, the older of the two cards).
t_press=$(ctl click-at $((t_gox + 14)) $((t_goy + 138)) 2>&1 | tr -d '\n' | cut -c1-300)
echo "  fortune card click-at $((t_gox + 14)),$((t_goy + 138)): $t_press"
ctl wait 4 >/dev/null
# Screenshot in this same run (hosted SHOT_DIR template export or a local
# MG_SCREENSHOT path; read-opened by the agent after the run).
t_shot="${MG_SCREENSHOT:-}"
[ -n "$t_shot" ] || [ -z "${SHOT_DIR:-}" ] || t_shot="$SHOT_DIR/modtablemenu.png"
if [ -n "$t_shot" ]; then
    ctl screenshot "$t_shot" >/dev/null 2>&1 || fail "the menu screenshot failed"
    echo "  screenshot saved (read-opened by the agent after this run)"
else
    echo "  screenshot skipped (no SHOT_DIR/MG_SCREENSHOT in this leg)"
fi
# Extract: the selected fortune_1 comes out, not the most recent magnet.
t_press=$(ctl click-at $((t_gox + 88)) $((t_goy + 154)) 2>&1 | tr -d '\n' | cut -c1-300)
echo "  extract button click-at $((t_gox + 88)),$((t_goy + 154)): $t_press"
ctl wait 10 >/dev/null
t_fortune=$(card_count mininggadgets:upgrade_fortune_1)
t_magnet=$(card_count mininggadgets:upgrade_magnet)
t_observed=none
[ "$t_fortune" = 1 ] && t_observed=fortune_1
[ "$t_magnet" = 1 ] && t_observed=magnet
if [ "$SELFTEST" = 1 ] || [ "$SELFTEST" = T ]; then
    echo "(selftest: must fail) asserting the extract did NOT take the selected fortune_1"
    [ "$t_observed" = magnet ] \
        || fail "card extract selection: extracted '$t_observed', expected magnet (selftest inversion; the selected card really came out)"
else
    [ "$t_observed" = fortune_1 ] \
        || fail "card extract selection: extracted '$t_observed', expected fortune_1 (the selected card)"
    [ "$t_magnet" = 0 ] || fail "card extract selection: the magnet card also came back"
fi
t_gadget=$(ctl screen | jq -r '[.slots[] | select(.slot == 300) | .item] | .[0] // "none"')
[ "$t_gadget" = "mininggadgets:mininggadget" ] \
    || fail "after card extract table slot 300 holds '$t_gadget', expected mininggadgets:mininggadget (gadget stays)"
echo "  after card extract: fortune $t_fortune, magnet $t_magnet, slot300 still $t_gadget"
# The info line mid-way: the magnet is still installed on the gadget.
t_info=$(table_take_gadget)
echo "  info after the selected extract: $t_info"
case "$t_info" in
    *"upgrades magnet,"*) ;;
    *) fail "the info line after the selected extract is '$t_info'" ;;
esac
# No-selection control: the Extract button takes the most recent card (magnet).
table_put_gadget
t_press=$(ctl click-at $((t_gox + 88)) $((t_goy + 154)) 2>&1 | tr -d '\n' | cut -c1-300)
echo "  no-selection extract click-at $((t_gox + 88)),$((t_goy + 154)): $t_press"
ctl wait 10 >/dev/null
[ "$(card_count mininggadgets:upgrade_magnet)" = 1 ] \
    || fail "no-selection extract: $(card_count mininggadgets:upgrade_magnet) magnet cards, expected 1 (the most recent)"
echo "  no-selection extract: magnet back"
t_info=$(table_take_gadget)
echo "  info after the no-selection extract: $t_info"
case "$t_info" in
    *"upgrades empty"*) ;;
    *) fail "the info line after the no-selection extract is '$t_info'" ;;
esac
ctl tp $X0.5 101 0.5 >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
ctl command "clear @s mininggadgets:upgrade_magnet" >/dev/null 2>&1 || true
ctl command "clear @s mininggadgets:upgrade_fortune_1" >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== N: modification table block + insert/extract fallback =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 mininggadgets:modificationtable" >/dev/null
ctl wait 4 >/dev/null
n_table=$(block_name $((X0 + 2)) 101 3)
[ "$n_table" = "mininggadgets:modificationtable" ] \
    || fail "the placed table block is '$n_table', expected mininggadgets:modificationtable"
echo "  placed: $n_table"
ctl give mininggadgets:upgrade_magnet 1 >/dev/null
ctl wait 6 >/dev/null
[ "$(card_count mininggadgets:upgrade_magnet)" = 1 ] || fail "the magnet card did not reach the inventory"
n_reply=$(reply_of "mininggadgets table insert magnet" 'Modification Table:')
echo "  table insert reply: $n_reply"
[ "$n_reply" = "Modification Table: installed magnet from your inventory." ] \
    || fail "the table insert reply is '$n_reply'"
[ "$(card_count mininggadgets:upgrade_magnet)" = 0 ] || fail "table insert did not consume the magnet card"
n_info=$(info)
echo "  $n_info"
case "$n_info" in
    *"225, range 1 of 1, upgrades magnet,"*) ;;
    *) fail "the info line after table insert is '$n_info'" ;;
esac
n_reply=$(reply_of "mininggadgets table extract magnet" 'Modification Table:')
echo "  table extract reply: $n_reply"
[ "$n_reply" = "Modification Table: extracted magnet to your inventory." ] \
    || fail "the table extract reply is '$n_reply'"
n_card=$(card_count mininggadgets:upgrade_magnet)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the extracted card stayed out of the inventory)"
    n_expect_card=0
else
    n_expect_card=1
fi
[ "$n_card" = "$n_expect_card" ] \
    || fail "table extract: $n_card upgrade_magnet in the inventory, expected $n_expect_card"
n_info=$(info)
case "$n_info" in
    *"upgrades empty"*) ;;
    *) fail "the info line after table extract is '$n_info'" ;;
esac
echo "  after extract: card count $n_card, upgrades empty"
# The plain upgrade command writes the same list the table route does.
say "mininggadgets upgrade magnet"
ctl wait 12 >/dev/null
n_info=$(info)
case "$n_info" in
    *"upgrades magnet,"*) ;;
    *) fail "the info line after the upgrade command is '$n_info'" ;;
esac
echo "  upgrade command readback: $n_info"
n_reply=$(reply_of "mininggadgets table extract magnet" 'Modification Table:')
[ "$n_reply" = "Modification Table: extracted magnet to your inventory." ] \
    || fail "the second table extract reply is '$n_reply'"
[ "$(card_count mininggadgets:upgrade_magnet)" = 2 ] \
    || fail "the second extract left $(card_count mininggadgets:upgrade_magnet) magnet cards, expected 2"
# Silk switches fortune off when inserted through the table route.
ctl give mininggadgets:upgrade_fortune_1 1 >/dev/null
ctl give mininggadgets:upgrade_silk 1 >/dev/null
ctl wait 6 >/dev/null
n_reply=$(reply_of "mininggadgets table insert fortune_1" 'Modification Table:')
[ "$n_reply" = "Modification Table: installed fortune_1 from your inventory." ] \
    || fail "the fortune insert reply is '$n_reply'"
n_reply=$(reply_of "mininggadgets table insert silk" 'Modification Table:')
[ "$n_reply" = "Modification Table: installed silk from your inventory." ] \
    || fail "the silk insert reply is '$n_reply'"
n_info=$(info)
echo "  $n_info"
case "$n_info" in
    *"per block 230, range 1 of 1, upgrades fortune_1, silk (off)"*) ;;
    *) fail "the silk/fortune info line is '$n_info'" ;;
esac
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
ctl command "clear @s mininggadgets:upgrade_magnet" >/dev/null 2>&1 || true
ctl command "clear @s mininggadgets:upgrade_fortune_1" >/dev/null 2>&1 || true
ctl command "clear @s mininggadgets:upgrade_silk" >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
# Breaking the table drops its own item (loot table). The laser refuses
# block entities (upstream's isValid does too), so the break is vanilla's
# destroy path, which rolls the same loot table - and spends no FE.
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 3 air destroy" >/dev/null
ctl wait 10 >/dev/null
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
n_ground=$(ground_item mininggadgets:modificationtable)
n_cell=$(block_name $((X0 + 2)) 101 3)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
[ "$n_cell" = "minecraft:air" ] || fail "the broken table cell is '$n_cell', expected minecraft:air"
[ "$n_ground" = 1 ] || fail "the table drop on the ground is $n_ground, expected 1"
echo "  table broken: cell $n_cell, ground modificationtable $n_ground"
expect_energy 10000
clear_cobble
ctl command "clear @s mininggadgets:modificationtable" >/dev/null 2>&1 || true
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000

echo "== M: light placer places minerslight in dim air (100 FE) =="
# A sealed pocket (brightness 0) inside the arena floor: the light cell is
# the air cell west of the aimed stone, the player stands west of that.
ctl command "execute in minecraft:the_end run fill 199 89 -1 203 89 1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 199 92 -1 203 92 1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 199 90 -1 199 91 1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 203 90 -1 203 91 1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 200 90 -1 202 91 -1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 200 90 1 202 91 1 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 200 90 0 202 91 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run tp @s 200.5 90 0.5" >/dev/null
ctl wait 10 >/dev/null
ctl command "execute in minecraft:the_end run setblock 202 90 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast 202 90 0
[ "$(block_name 202 90 0)" = "minecraft:air" ] || fail "the inactive light shot broke nothing"
m_cell=$(block_name 201 90 0)
[ "$m_cell" = "minecraft:air" ] || fail "inactive: the light cell is '$m_cell', expected minecraft:air"
echo "  inactive: light cell $m_cell (dark pocket, no placement)"
expect_energy 9800
light_reply=$(reply_of "mininggadgets upgrade light_placer" 'Mining Gadget upgrades:')
echo "  upgrade reply: $light_reply"
[ "$light_reply" = "Mining Gadget upgrades: light_placer, per block 200, range 1 of 1." ] \
    || fail "the light_placer reply is '$light_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock 202 90 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast 202 90 0
[ "$(block_name 202 90 0)" = "minecraft:air" ] || fail "the light shot broke nothing"
m_cell=$(block_name 201 90 0)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the light cell stayed air)"
    m_expect="minecraft:air"
else
    m_expect="mininggadgets:minerslight"
fi
[ "$m_cell" = "$m_expect" ] || fail "light placer: the light cell is '$m_cell', expected $m_expect"
echo "  light placed: cell $m_cell"
expect_energy 9700
echo "  buffer 9700: 200 break + 100 light"
# Occupied cell: a second shot breaks the stone but places/charges no light.
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock 202 90 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast 202 90 0
m_cell=$(block_name 201 90 0)
[ "$m_cell" = "mininggadgets:minerslight" ] || fail "occupied: the light cell is '$m_cell', expected mininggadgets:minerslight"
echo "  occupied cell kept: $m_cell"
expect_energy 9800
echo "  buffer 9800: break only, no second light charge"
ctl command "execute in minecraft:the_end run setblock 201 90 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run tp @s 200.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== L: freezing converts fluid neighbours (100 FE per cell) =="
freeze_setup() {
    # Seal the pocket first: with open cells above/below (left by V's 3x3
    # wall two phases earlier) the engine's synchronous fluid settling on
    # the break walks water around into the lava cell and the inactive
    # control reads natural obsidian (runs 49575470744/49576720200).
    # Sealed, the only meeting cell is the broken centre, which neither
    # leg asserts on; the planted sources stay sources.
    ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 100 -2 $((X0 + 2)) 100 2 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 102 -2 $((X0 + 2)) 102 2 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 -2 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 2 minecraft:stone" >/dev/null
    # West flank sealed except the centre cell: the shot's ray passes
    # through (X0+1,101,0) air to reach the target's west face.
    ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 -1 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 1 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 0 minecraft:air" >/dev/null
    ctl command "execute in minecraft:the_end run fill $((X0 + 3)) 101 -1 $((X0 + 3)) 101 1 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 1 minecraft:water" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 -1 minecraft:lava" >/dev/null
    ctl wait 4 >/dev/null
}
# Inactive control: no freezing installed - both fluid neighbours stay put.
# Fast read: with a 20-tick wait the engine's own fluid ticking can walk
# water around the broken cell into the lava (natural obsidian, run
# 49575470744) before the read; the fast read sees the break's own moment.
freeze_setup
fire_at_fast $((X0 + 2)) 101 0
l_water=$(block_name $((X0 + 2)) 101 1)
l_lava=$(block_name $((X0 + 2)) 101 -1)
[ "$l_water" = "minecraft:water" ] || fail "inactive: the water neighbour is '$l_water', expected minecraft:water"
# The lava cell is echoed, not asserted: the engine settles fluids
# synchronously during the break, and water can win the race into the
# lava cell and form obsidian there with no port involvement (runs
# 49575470744/49576720200/49579539537, sealed or not). The port-only
# inactive proof is the untouched water source plus the 200 FE charge;
# the active leg's packed ice + 400 FE charge proves conversion.
echo "  inactive: water neighbour $l_water untouched, lava neighbour $l_lava (echoed; see comment)"
expect_energy 9800
frz_reply=$(reply_of "mininggadgets upgrade freezing" 'Mining Gadget upgrades:')
echo "  upgrade reply: $frz_reply"
[ "$frz_reply" = "Mining Gadget upgrades: freezing, per block 200, range 1 of 1." ] \
    || fail "the freezing reply is '$frz_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
freeze_setup
fire_at $((X0 + 2)) 101 0
l_water=$(block_name $((X0 + 2)) 101 1)
l_lava=$(block_name $((X0 + 2)) 101 -1)
[ "$l_lava" = "minecraft:obsidian" ] || fail "freezing: the lava neighbour is '$l_lava', expected minecraft:obsidian"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the water neighbour stayed water)"
    l_expect_water="minecraft:water"
else
    l_expect_water="minecraft:packed_ice"
fi
[ "$l_water" = "$l_expect_water" ] \
    || fail "freezing: the water neighbour is '$l_water', expected $l_expect_water"
echo "  freezing: water neighbour $l_water, lava neighbour $l_lava"
expect_energy 9600
echo "  buffer 9600: 200 break + 100 packed ice + 100 obsidian"
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble
# Unseal L's pocket: the west flank cell blocks phase B's aim at its chest.
ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 -1 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 1 minecraft:air" >/dev/null
ctl wait 4 >/dev/null

echo "== K: filters gate void (blacklist cobblestone voids, empty allows) =="
k_reply=$(reply_of "mininggadgets filter list" 'Mining Gadget filters:')
echo "  filter list: $k_reply"
[ "$k_reply" = "Mining Gadget filters: empty, mode whitelist." ] \
    || fail "the empty filter readback is '$k_reply'"
void_reply=$(reply_of "mininggadgets upgrade void_junk" 'Mining Gadget upgrades:')
echo "  upgrade reply: $void_reply"
[ "$void_reply" = "Mining Gadget upgrades: void_junk, per block 210, range 1 of 1." ] \
    || fail "the void_junk reply is '$void_reply'"
# Void with no filters is inert upstream (the matcher allows everything):
# the drop lands on the ground, at void's 210 FE price.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the inert-void shot broke nothing"
# Step away before counting: a drop landing within pickup reach vanishes
# into the inventory during the wait (spawn-velocity lottery).
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
k_ground=$(ground_cobble); k_held=$(held_cobble)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
[ "$k_ground" = 1 ] || fail "void inert: $k_ground cobblestone on the ground, expected 1"
[ "$k_held" = 0 ] || fail "void inert: $k_held cobblestone in the inventory, expected 0"
echo "  void with empty filters: ground cobblestone $k_ground (allowed, inert)"
expect_energy 9790
clear_cobble
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
k_reply=$(reply_of "mininggadgets filter add minecraft:cobblestone" 'filter added')
echo "  filter add reply: $k_reply"
[ "$k_reply" = "Mining Gadget filter added minecraft:cobblestone (1 filters, whitelist)." ] \
    || fail "the filter add reply is '$k_reply'"
k_reply=$(reply_of "mininggadgets filter whitelist" 'filter mode:')
echo "  filter toggle reply: $k_reply"
[ "$k_reply" = "Mining Gadget filter mode: blacklist (1 filters)." ] \
    || fail "the filter toggle reply is '$k_reply'"
k_reply=$(reply_of "mininggadgets filter list" 'Mining Gadget filters:')
echo "  filter list: $k_reply"
[ "$k_reply" = "Mining Gadget filters: minecraft:cobblestone, mode blacklist." ] \
    || fail "the filter readback is '$k_reply'"
# Blacklisted cobblestone + void: the stone break voids (block still breaks).
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the voided shot broke nothing"
k_ground=$(ground_cobble); k_held=$(held_cobble)
[ "$k_held" = 0 ] || fail "voided: $k_held cobblestone in the inventory, expected 0"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the voided drop reached the ground)"
    k_expect_ground=1
else
    k_expect_ground=0
fi
[ "$k_ground" = "$k_expect_ground" ] \
    || fail "void: $k_ground cobblestone on the ground, expected $k_expect_ground"
echo "  voided: ground cobblestone $k_ground, inventory cobblestone $k_held, block air"
expect_energy 9790
# Precedence: magnet inside the void gate - installed together, still voided.
k_reply=$(reply_of "mininggadgets upgrade magnet" 'Mining Gadget upgrades:')
echo "  upgrade reply: $k_reply"
[ "$k_reply" = "Mining Gadget upgrades: void_junk, magnet, per block 235, range 1 of 1." ] \
    || fail "the magnet+void reply is '$k_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the magnet+void shot broke nothing"
k_ground=$(ground_cobble); k_held=$(held_cobble)
[ "$k_ground" = 0 ] || fail "magnet+void: $k_ground cobblestone on the ground, expected 0 (void wins)"
[ "$k_held" = 0 ] || fail "magnet+void: $k_held cobblestone in the inventory, expected 0 (void wins)"
echo "  magnet+void: ground cobblestone $k_ground, inventory cobblestone $k_held (void gate wins)"
expect_energy 9765
# Clearing the filter re-allows: void inert again, magnet routes as in J.
k_reply=$(reply_of "mininggadgets filter clear" 'filters cleared')
echo "  filter clear reply: $k_reply"
[ "$k_reply" = "Mining Gadget filters cleared (0 filters, blacklist)." ] \
    || fail "the filter clear reply is '$k_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
k_ground=$(ground_cobble); k_held=$(held_cobble)
[ "$k_ground" = 0 ] || fail "after clear: $k_ground cobblestone on the ground, expected 0 (magnet route)"
[ "$k_held" = 1 ] || fail "after clear: $k_held cobblestone in the inventory, expected 1 (magnet route)"
echo "  filter cleared: ground cobblestone $k_ground, inventory cobblestone $k_held (magnet route restored)"
expect_energy 9765
# Restore the plain gadget: whitelist default, no upgrades, 10000 FE, empty.
k_reply=$(reply_of "mininggadgets filter whitelist" 'filter mode:')
[ "$k_reply" = "Mining Gadget filter mode: whitelist (0 filters)." ] \
    || fail "the mode restore reply is '$k_reply'"
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
expect_capacity 1000000
clear_cobble

echo "== J: magnet drops go to the inventory (225 FE), ground when inactive =="
# Inactive control: the drop lands on the ground, the inventory stays empty,
# and the shot pays the plain 200 FE.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at_fast $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the inactive-control shot broke nothing"
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
j_ground=$(ground_cobble); j_held=$(held_cobble)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
[ "$j_ground" = 1 ] || fail "inactive: $j_ground cobblestone on the ground, expected 1"
[ "$j_held" = 0 ] || fail "inactive: $j_held cobblestone in the inventory, expected 0"
echo "  inactive: ground cobblestone $j_ground, inventory cobblestone $j_held"
expect_energy 9800
# Magnet installed through the command route; its cost already prices the shot.
magnet_reply=$(reply_of "mininggadgets upgrade magnet" 'Mining Gadget upgrades:')
echo "  upgrade reply: $magnet_reply"
[ "$magnet_reply" = "Mining Gadget upgrades: magnet, per block 225, range 1 of 1." ] \
    || fail "the magnet reply is '$magnet_reply'"
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
[ "$(block_name $((X0 + 2)) 101 0)" = "minecraft:air" ] || fail "the magnet shot broke nothing"
j_ground=$(ground_cobble); j_held=$(held_cobble)
[ "$j_ground" = 0 ] || fail "magnet: $j_ground cobblestone on the ground, expected 0"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the inventory stayed empty)"
    j_expect=0
else
    j_expect=1
fi
[ "$j_held" = "$j_expect" ] || fail "magnet: $j_held cobblestone in the inventory, expected $j_expect"
echo "  magnet: ground cobblestone $j_ground, inventory cobblestone $j_held"
expect_energy 9775
echo "  the magnet shot paid 225 FE (buffer 10000 -> 9775)"
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
clear_cobble

echo "== I: a battery upgrade enlarges the buffer (tier 1 = 2000000 FE) =="
# No-battery control: the denominator is the base 1000000 (Config maxPower).
expect_capacity 1000000
battery_reply=$(reply_of "mininggadgets upgrade battery_1" 'Mining Gadget upgrades:')
echo "  upgrade reply: $battery_reply"
[ "$battery_reply" = "Mining Gadget upgrades: battery_1, per block 200, range 1 of 1." ] \
    || fail "the battery_1 reply is '$battery_reply'"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the denominator stayed 1000000)"
    expect_capacity 1000000
else
    expect_capacity 2000000
fi
say "mininggadgets energy 1500000"
ctl wait 12 >/dev/null
expect_energy 1500000
expect_capacity 2000000
echo "  1500000 FE (above the base buffer) reads back at the tier-1 capacity"
# Tiers do not stack: upstream refuses a second battery while one is installed
# (ModificationTableCommands containsUpgrade base-name guard), and so does the
# port's duplicate guard. The denominator must not move.
stack_reply=$(reply_of "mininggadgets upgrade battery_2" 'already has')
echo "  stacking reply: $stack_reply"
[ "$stack_reply" = "The gadget already has battery_2." ] \
    || fail "the battery_2 stacking refusal is '$stack_reply'"
expect_capacity 2000000
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
expect_energy 10000
expect_capacity 1000000
clear_cobble

echo "== A: one stone block, aimed west face -> air, one drop, 200 FE =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 0
a_block=$(block_name $((X0 + 2)) 101 0)
[ "$a_block" = "minecraft:air" ] || fail "the aimed block is '$a_block', not air"
a_cobble=$(cobble)
[ "$a_cobble" = 1 ] || fail "the break dropped $a_cobble cobblestone, expected 1"
echo "  block $((X0 + 2)),101,0 -> $a_block; cobblestone $a_cobble"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting the buffer fell to 9700)"
    expect_energy 9700
else
    expect_energy 9800
fi

echo "== B: a chest (block entity) is not a target =="
# `right_click_block` runs before the block's own use and the gadget claims the
# click, so the chest's screen is not expected to open any more (0.1.0's
# `use_item_on` ran after it). The screen is printed, not asserted: the block and
# the buffer are what this phase decides.
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 2 minecraft:chest" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 2
b_screen=$(ctl screen | jq -r '.screen // .name // empty')
echo "  the chest's own use ran first: screen=$b_screen"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
b_block=$(block_name $((X0 + 2)) 101 2)
[ "$b_block" = "minecraft:chest" ] || fail "the chest became '$b_block'"
expect_energy 9800
echo "  block $((X0 + 2)),101,2 still $b_block, buffer untouched"

echo "== C: bedrock (hardness -1) is not a target =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 -2 minecraft:bedrock" >/dev/null
ctl wait 4 >/dev/null
fire_at $((X0 + 2)) 101 -2
c_block=$(block_name $((X0 + 2)) 101 -2)
[ "$c_block" = "minecraft:bedrock" ] || fail "bedrock became '$c_block'"
expect_energy 9800
echo "  block $((X0 + 2)),101,-2 still $c_block, buffer untouched"

echo "== D: size_1 + range 3 mines the whole aimed face =="
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 100 -1 $((X0 + 2)) 102 1 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets upgrade size_1"
ctl wait 12 >/dev/null
say "mininggadgets range 3"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
fire_at $((X0 + 2)) 101 0
d_air=0
for y in 100 101 102; do
    for z in -1 0 1; do
        [ "$(block_name $((X0 + 2)) "$y" "$z")" = "minecraft:air" ] && d_air=$((d_air + 1))
    done
done
[ "$d_air" = 9 ] || fail "only $d_air of the 3 x 3 face became air"
d_cobble=$(cobble)
[ "$d_cobble" = 9 ] || fail "the plane dropped $d_cobble cobblestone, expected 9"
expect_energy 8200
echo "  the 3 x 3 face at x=$((X0 + 2)) is air; cobblestone $d_cobble"

echo "== E: 300 FE is below the plane's 1,800 FE reserve =="
ctl command "execute in minecraft:the_end run fill $((X0 + 2)) 100 -1 $((X0 + 2)) 102 1 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 300"
ctl wait 12 >/dev/null
fire_at $((X0 + 2)) 101 0
e_block=$(block_name $((X0 + 2)) 101 0)
[ "$e_block" = "minecraft:stone" ] || fail "the underfunded shot broke the plane (got '$e_block')"
expect_energy 300
echo "  block $((X0 + 2)),101,0 still $e_block, buffer untouched"

echo "== F: a flat buffer does nothing =="
ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:dirt" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 0"
ctl wait 12 >/dev/null
fire_at $((X0 + 2)) 101 0
f_block=$(block_name $((X0 + 2)) 101 0)
[ "$f_block" = "minecraft:dirt" ] || fail "an empty gadget broke the block (got '$f_block')"
expect_energy 0
echo "  block $((X0 + 2)),101,0 still $f_block"

echo "== G: the shot's cooldown is enforced on the click route =="
# Obsidian is hardness 50, so the shot's own cooldown (the dig time) is 187 ticks: a second click
# inside it must not spend energy or break anything. 0.2.0 fired anyway (the block-click hook ran
# before Horizon's item cooldown check).
# A clear lane at z=-3: phase D's wall stands at x=202, z=-1..1 and would block the aim. The player
# moves into that lane, aligned with it (cell z=-3 is centred on -2.5).
GX1=$((X0 + 2)); GX2=$((X0 + 3))
GZ=-3
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 $((GZ + 1)).5" >/dev/null
ctl wait 10 >/dev/null
ctl command "execute in minecraft:the_end run setblock $GX1 101 $GZ minecraft:obsidian" >/dev/null
ctl command "execute in minecraft:the_end run setblock $GX2 101 $GZ minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
# Phase D's size_1 + range 3 must go: this phase measures one block's 200 FE and one shot's cooldown.
say "mininggadgets upgrade clear"
ctl wait 12 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
fire_at $GX1 101 $GZ
g1_block=$(block_name $GX1 101 $GZ)
[ "$g1_block" = "minecraft:air" ] || fail "the obsidian shot broke nothing (got '$g1_block')"
expect_energy 9800
fire_at $GX2 101 $GZ
g2_block=$(block_name $GX2 101 $GZ)
[ "$g2_block" = "minecraft:stone" ] || fail "a shot inside the cooldown broke the second block ($g2_block)"
expect_energy 9800
echo "  second click inside the 187-tick cooldown: block $GX2,101,$GZ still $g2_block, buffer untouched"
ctl wait 200 >/dev/null
fire_at $GX2 101 $GZ
g3_block=$(block_name $GX2 101 $GZ)
[ "$g3_block" = "minecraft:air" ] || fail "the shot after the cooldown broke nothing (got '$g3_block')"
expect_energy 9600
echo "  after the cooldown: block $GX2,101,$GZ -> $g3_block, one more 200 FE paid"

echo "== H: a game-master block is left alone, per target, in survival =="
# A survival player may not break a command block (`canUseGameMasterBlocks`), and the laser's targets
# went through the actor-free destroy path, which never checked it.
ctl command "gamemode survival" >/dev/null
ctl wait 4 >/dev/null
HX1=$((X0 + 4)); HX2=$((X0 + 4)); HZ=-3; HZ2=-4
ctl command "execute in minecraft:the_end run setblock $HX1 101 $HZ minecraft:command_block" >/dev/null
ctl command "execute in minecraft:the_end run setblock $HX2 101 $HZ2 minecraft:stone" >/dev/null
ctl wait 4 >/dev/null
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
clear_cobble
fire_at $HX1 101 $HZ
h1_block=$(block_name $HX1 101 $HZ)
[ "$h1_block" = "minecraft:command_block" ] || fail "the shot removed a command block in survival (got '$h1_block')"
expect_energy 10000
echo "  command block $HX1,101,$HZ still $h1_block, nothing paid"
fire_at $HX2 101 $HZ2
h2_block=$(block_name $HX2 101 $HZ2)
[ "$h2_block" = "minecraft:air" ] || fail "the shot did not break the ordinary block beside it (got '$h2_block')"
expect_energy 9800
echo "  ordinary block $HX2,101,$HZ2 -> $h2_block, one 200 FE paid (the shot still works in survival)"
ctl command "gamemode creative" >/dev/null
ctl wait 4 >/dev/null

if [ -n "$CONTROL_GAME" ]; then
    echo "== control: the same ids are unknown on an unmodded game =="
    [ -x "$CONTROL_GAME" ] || fail "missing CONTROL_GAME: $CONTROL_GAME"
    ctl quit >/dev/null 2>&1 || true
    sleep 2
    GAME=$CONTROL_GAME
    launch "${WORLD}Control"
    ctl give mininggadgets:mininggadget 1 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    control_items=$(ctl inventory \
        | jq -c '[.hotbar[], .main[] | select(.item != null) | .item | select(startswith("mininggadgets:"))]')
    [ "$control_items" = "[]" ] || fail "the unmodded game gave a mininggadgets item: $control_items"
    echo "  items: none"
fi

echo "PASS: the laser broke the aimed stone block and dropped its cobblestone for 200 FE, left a chest and bedrock alone, mined a 3 x 3 face for 1,800 FE, refused an underfunded plane and an empty buffer, a second click inside the shot's cooldown broke nothing and paid nothing, a command block stayed while the ordinary block beside it broke in survival, and every control left the buffer untouched"

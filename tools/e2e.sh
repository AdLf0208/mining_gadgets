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
#  N  modification table (command-backed subset, no menu lands yet): the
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
# SELFTEST=1 flips N's extract-count assertion (M's, L's, K's, J's, I's and
# A's are unreachable after it): it must FAIL naming the observed count.
set -Eeuo pipefail
export LC_ALL=C
[ -z "${MG_DEBUG:-}" ] || set -x

CLONE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite
PORT=$CLONE/ports/mininggadgets
PIN_BIN=$CLONE/ports/_shared/bin/horizon-7ec3f5b
CTL=${CTL:-$PIN_BIN/horizon-ctl}
# A launcher-built game carrying this package (see the header). There is no
# default: `tools/horizon.py build` produced a game with a `mixins/` bundle, a
# shape that no longer loads.
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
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

SCRATCH=$(mktemp -d /tmp/opencode/mininggadgets-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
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

# `/mininggadgets info`'s line for the held gadget.
info() {
    say "mininggadgets info"
    ctl wait 12 >/dev/null
    ctl messages 12 | jq -r '.chat[]' | grep -m1 'Mining Gadget:' || true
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
# Breaking the table drops its own item (loot table), mined for 200 FE.
say "mininggadgets energy 10000"
ctl wait 12 >/dev/null
fire_at_fast $((X0 + 2)) 101 3
ctl command "execute in minecraft:the_end run tp @s $((X0 - 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
n_ground=$(ground_item mininggadgets:modificationtable)
n_cell=$(block_name $((X0 + 2)) 101 3)
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 10 >/dev/null
[ "$n_cell" = "minecraft:air" ] || fail "the broken table cell is '$n_cell', expected minecraft:air"
[ "$n_ground" = 1 ] || fail "the table drop on the ground is $n_ground, expected 1"
echo "  table broken: cell $n_cell, ground modificationtable $n_ground"
expect_energy 9800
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
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 0 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 1 minecraft:water" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 2)) 101 -1 minecraft:lava" >/dev/null
    # Water from an earlier break flows along the row into the east/west
    # neighbours; clear them so the freeze charge counts only the two
    # planted source cells (the flowed cells convert too, correctly).
    ctl command "execute in minecraft:the_end run setblock $((X0 + 1)) 101 0 minecraft:air" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $((X0 + 3)) 101 0 minecraft:air" >/dev/null
    ctl wait 4 >/dev/null
}
# Inactive control: no freezing installed - both fluid neighbours stay put.
freeze_setup
fire_at $((X0 + 2)) 101 0
l_water=$(block_name $((X0 + 2)) 101 1)
l_lava=$(block_name $((X0 + 2)) 101 -1)
[ "$l_water" = "minecraft:water" ] || fail "inactive: the water neighbour is '$l_water', expected minecraft:water"
[ "$l_lava" = "minecraft:lava" ] || fail "inactive: the lava neighbour is '$l_lava', expected minecraft:lava"
echo "  inactive: water neighbour $l_water, lava neighbour $l_lava (untouched)"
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

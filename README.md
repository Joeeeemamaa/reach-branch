# Reach Branch

A facility-management roguelike that runs in a terminal, and in the browser through WebAssembly. You run a branch in the Ashen Reach of Veridion, the world of my [VeilNet](https://github.com/Joeeeemamaa) project: ten days, three shifts a day, and a handful of anomalies whose rules you have to learn before they cost you your staff.

```
 REACH BRANCH │ B.A.C. Sable Annex │ Day 1/10 · AFTERNOON shift
 Data 4/6  Funds 20  Exposure ▱▱▱▱▱▱▱▱▱▱ 0/10  Strikes ···
┏━━━━━━━━━━━━━━━━━━━━━━━━┳━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃CONTROL                 ┃ BREAK ROOM                                      │▲│┃
┃Data · day              ┃ ☺Gideon                                         │ │┃
┃◉ 4 staff               ┃                                                 │ │┃
┣━━━━━━━━━━━━━━━━━━━━━━━━╋━━━━━━━━━━━━━━━━━━━━━━━━┳━━━━━━━━━━━━━━━━━━━━━━━━┫ │┃
┃≈ #4418 Archive Cat     ┃☎ #0731 Wrong Number   ☾┃◷ #3112 Borrowed-Time Wa┃ │┃
┃☺Wren·Obs    ☺Tobin·Tend┃☺Fenna·Talk             ┃                        ┃ │┃
┃▱▱▱▱ O✓T✓K·S?           ┃▰▰▱▱ O?T?K✗S?           ┃▱▱▱▱▱ O?T?K?S?          ┃ │┃
┣━━━━━━━━━━━━━━━━━━━━━━━━╋━━━━━━━━━━━━━━━━━━━━━━━━╋━━━━━━━━━━━━━━━━━━━━━━━━┫ │┃
┃░░░░░░    sealed    ░░░░┃░░░░░░    sealed    ░░░░┃░░░░░░    sealed    ░░░░┃ │┃
```

## How it plays

- **Pick a side each run.** As a **B.A.C. branch director** you contain and study, and the Patrons pay for Data. As a **Skarn Works site lead** you harvest the anomalies for "energy", which only extraction earns.
- **The facility is a cutaway view**: a control room and break room on top, containment floors below, an elevator shaft on the side. Each new anomaly unseals a room.
- **Every shift**, move to a room and pick who works there and how: **Observe**, **Tend**, **Talk**, **Seal**, or **Extract** (collectors only). Press Space and watch: staff take the shaft down to their rooms, and each room flashes green, red, or BREACH.
- **Every anomaly reacts its own way.** Tending the Static Man keeps his signal stable; talking to him is a mistake. The Drink and the Mirror Nurse must be refused out loud, which takes nerve. Answer the Wrong Number twice and you lose that person. The Archive Cat only gets dangerous if you corner it.
- **You start knowing nothing.** A reaction is learned when someone tries it, or when research reveals it. Observing teaches the most.
- **Run tests.** Once a shift, press `t` on a room to send one person into the **test chamber**. Try light, sound, food, an object, coming close or staying quiet, and watch the anomaly's mood move between calm, uneasy and angry. What calms it stops working if you repeat it. Each anomaly has four findings, and **two of them only show while it's angry**, a step or two from a breach. Find all four and you learn its containment rule: no more overnight drift, and its work pays more.
- **Unrest** is the anomaly's mood. It builds when work goes wrong, at night for nocturnal anomalies, and overnight for cells nobody handled well. A full bar is a **breach**.
- **Breaches are played out on the map.** The loose anomaly moves one room a turn towards the exit. Each turn, send someone to use light, sound, food, an object, themselves or silence on it, or to hold the door and get hurt. What you learned in tests tells you what calms it. Nobody can act twice in a row, and nothing works twice in a row. If it gets outside, Exposure jumps by its threat.
- **Choose your arrivals.** On days 3, 5, 7 and 9 you take one of three sealed files, with only the escort's note to go on. Dangerous ones pay more. Then you pick its room, and **neighbours matter**: some calm each other overnight, some make each other worse.
- **Staff** have Body and Mind. At 0 Body they die. The first time their Mind hits 0 they crack and turn **paranoid**, **reckless** or **withdrawn**, or now and then find their nerve and become **resolute**; the second time they quit. People who share shifts become friends, rest better together, and take a loss hard. Resting heals; funds buy new hires, treatment and reinforcements.
- **Meet the daily quota** or take a strike. Three strikes or full Exposure ends the run. Survive ten days to win. Each run deals different anomalies, staff and events, from a seed you can replay.
- **The archive is permanent.** Every finding and neighbour effect you discover is kept between runs, in the browser's storage or a small file for the terminal version. One finding lets you recognise an anomaly on a sealed file; all four mean later runs start out knowing how it takes every kind of work. There are 48 to collect. The cameras on the main menu only show what you have on file.
- **Close it whenever you like.** The run in progress is saved after every key, and **Continue** picks it up where you left. Each side has its own briefing, morning memos and endings, which can be turned off in the options.

The anomalies come from my B.A.C. compendium for Veridion (the Static Man, the Mirror Nurse, the Drink, the Menders, the Red-Eyed Sleeper…), with two written for the game: the Lantern Moth and the Second Shift. Their in-game reactions follow each record's rules.

## Run it

**Terminal** (Windows Terminal, macOS Terminal, any Linux terminal; at least 80×25):

```
cargo run --release            # a random run
cargo run --release -- 42      # replay seed 42
```

Keys: arrows move between rooms · Enter assign (or the roster, from Control) · Tab roster · t test · d anomaly file · r rest · Space run the shift (any key skips the animation) · l log · ? how to play · Esc back or pause menu · Ctrl+C quit (the run is saved).

**Browser:**

```
rustup target add wasm32-unknown-unknown
./build-web.sh                 # builds web/reach_branch.wasm
npx serve web                  # or any static file server
```

## How it's built

- **Rust, no dependencies.** The terminal front end talks to the Windows console API directly (and `stty` on macOS/Linux) for raw keys, and draws with ANSI escape codes.
- **One core, two front ends.** `game.rs` holds the rules, `ui.rs` the facility screens, `ui/menu.rs` the menus, `story.rs` the texts, and both render into one 80×25 grid of styled characters (`frame.rs`). The terminal prints it; the browser draws it on a canvas, one character per cell, so symbols never shift the columns.
- **Tiny WebAssembly.** The web build is about 220 KB, with a handful of plain exported functions (start, key, tick, render, load, save) and no JavaScript glue generator.
- **Seeded and tested.** A small xorshift generator makes every run replayable, so a saved run is just its seed and the keys pressed so far, played back in an instant; tests cover the reactions, breaches, refusing, research unlocks, the test chamber, playable breaches, neighbours, the archive file, random runs saved and resumed, every screen, and that the same seed replays the same run. `cargo run --release --example balance` plays thousands of runs with simple strategies to check the balance.

## Credits

Game, code and the Veridion setting by Joeeeemamaa. Inspired by the containment-management genre; all anomalies, names and art are original.

MIT License.

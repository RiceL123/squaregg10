# Squarea_10

![cover](assets/squaregg-chan.png)

Clear tiles in a rectangle that add up to 10.

## Controls

A round lasts 200 seconds. Drag over the tiles with the mouse or click two opposite corners, or use the keyboard or a
gamepad:

| | Keyboard | Gamepad |
|---|---|---|
| Move | Arrow keys | D-pad or left stick |
| Start a selection, and again to finish it | Space | South (A / Cross) |
| Cancel the selection | Backspace | East (B / Circle) |
| Hint in a puzzle | H | North (Y / Triangle) |

Moving off one side of the board comes back on at the other.

All of these can be changed under Controls in the settings, and are saved. Only the left stick always moves. In the menus
A presses the selected button, and B goes back from every screen. In the browser, keys that the game has no use
for do what they do on every page, such as F5 and everything with Ctrl, Alt or Cmd.

Escape, Start on a gamepad, or ☰ beside the score opens a menu to restart, get a new map, see how to play, and change the
skin and the settings. When there is nothing left to pop, End round goes straight to the results. The round isn't paused
meanwhile, and neither is it while the tab or window is in the background. The house beside the score goes home. Both also
work when the round is over: the results come back when the menu on top of them closes. Escape goes home from there.

On a phone, drag a finger over the tiles or tap two opposite corners. A second finger cancels the selection. Held upright, the board lies on its side
so that the tiles are bigger; it is still the same map.

When nothing on the board adds up to 10 any more, the eggs that are left shuffle by themselves, so that there is
something to pop again. That happens at the moment when a hint would have come: after 8 seconds without doing anything,
also if the hints are turned off. In versus it's up to whoever has waited that long first, and bots wait just as long
before they go on. The points and the combo stay. It only happens if it helps: five 9s never add up to 10, wherever
they are, so those stay where they are. The same eggs in the same places always shuffle in the same way, for everyone in
versus and also for the bots. [`shuffle.rs`](../squaregg_rules/src/shuffle.rs) does that, and
[`shuffle.ex`](../../site/lib/squaregg_site/coop/shuffle.ex) when the Phoenix app hosts the round. Puzzles don't shuffle.

When you haven't done anything for 8 seconds, some eggs that add up to 10 shake as a hint, and again every few seconds
until you do. In versus everyone gets their own hints.

## Maps

Every board is a map with a number from 000000 to 999999, which is shown above it. The same number is the same board
for everyone, also in versus. Play one by its number under Maps in the menu, or with a link that ends in
`#/maps/123456`. Share copies such a link, and Retry plays the same map again. Watch a bot has a bot play the map, and
you choose [which one](#the-bots).

## Puzzles

A puzzle is a board with a goal: get that many points and it's solved. Sparse ones have few eggs with a lot of room
between them, so it's about big areas and the order in which the eggs go. Dense ones are a block of eggs without any room
in it, so it's about long combos. There are three ways to get one:

- The daily puzzle is the same for everyone, and a new one comes at midnight where the player is. Sparse and dense ones
  take turns.
- Random puzzles have a number like the maps, and the same number is the same puzzle for everyone.
- 24 were picked. They get harder with their number, but all of them can be played from the start.

There is no time limit. The bar above the board fills up until the puzzle is solved. Every pop can be taken back with the
key that cancels a selection, or with Undo below the board. Restart is there too, and can be taken back as well. Eggs
don't shake here, but there is help below the board for everyone who wants it:

- Hint (H) tells something about the next pop: first its combo, then also how big its area is, and then it shows where it
  is. Squaregg Bot looks for a way to the goal from where you are, and that's the first pop of it. If there is none any
  more, the hint is to undo something.
- Solution has the bot solve the puzzle from the start. It can be paused, and Go back leads to your own board.

The results say how long it took, how often something was taken back, how many hints there were, and how hard the puzzle
is. The time stands still while a menu is open or the bot shows the solution. The best times of the daily and the picked
ones are saved, but only without help.

What solved a puzzle can be watched again, right after it and from Replays in the menu. It's only the pops that counted,
at a pace of its own, without the undos and the time it took to think.

Daily and random puzzles aren't stored anywhere:
[`generator.rs`](../squaregg_rules/src/puzzles/generator.rs) makes them from their number in a few hundredths of a
second. It fills a few boards and keeps the one where a plan helps the most. Then it plays that a hundred times like
someone who only looks one pop ahead. How often that gets enough points is how hard a goal is: at least 20% is easy, 6% is
medium, 1% is hard, and less is expert. No goal is higher than what it got itself, so every puzzle can be solved. Any
change to it makes other puzzles out of the same links, and a test fails then.

The picked ones are in [`puzzles.txt`](../squaregg_rules/src/puzzles.txt), as they look on the screen. A new one goes
after the others of its kind, as the best times are saved by their number. This goes through 400 boards with 12 eggs, with
the bot to find out how many points are possible, and prints the best one:

```sh
cargo run --release -p squaregg_bot --example puzzles -- sparse 12 hard 400   # or: dense 6x5 hard 400
```

A test has the bot solve all of the picked puzzles, and some of the others.

## Skins

Skins in the menu changes what the eggs look like, also during a round. It's only for you: in versus the others keep
theirs, and maps and replays stay the same. Make your own takes a colour for egg 1, one for egg 9 and a pattern, and the
eggs in between get the colours in between. The numbers turn dark or light by themselves so that they can always be read.

To add one, write how it paints a pixel in `src/skins/painted.rs` and list it in `src/skins.rs`. The tests check its
numbers. A skin is saved by its id, so don't change that later.

## Appearance

Appearance in the settings turns off what you don't want to see, also during a round. It's saved, and only for you:

- The words for the points of an area and of a combo, each on their own.
- What it says about eggs that don't add up to 10: `7 < 10`, only `7`, or nothing. The sound for it stays.
- GO! at the start, the yellow last area, the hints, the stats during a round, the number of the map, and the eggs
  behind the menu.

At first all of it is there.

## Addresses

In the browser every screen has its own address, so back, forward and refreshing work: `#/how-to-play`,
`#/maps/123456`, `#/maps/123456/bots`, `#/maps/123456/bot`, `#/maps/123456/bot/combo-bot`, `#/play/123456`,
`#/puzzles`, `#/puzzles/sparse/3`, `#/puzzles/random/123456`, `#/puzzles/daily/2026-12-17`, `#/versus/123456`,
`#/replays`, `#/skins`, `#/skins/own`, `#/settings`, `#/settings/appearance`, `#/settings/controls` and `#/about`.
Opening `#/play/123456` shows that map, ready to start, `#/maps/123456/bot` has the strongest bot play it, the same with
the id of another bot has that one play it, `#/puzzles/daily` leads to the puzzle of today, and `#/skins/galaxy` puts
that skin on.

## Versus and replays

In versus everyone pops from the same board, and sees what the others are pointing at and selecting. The eggs that someone
pops are gone for everyone, and a pop that touches the last one goes on with the combo, whoever made it. The score above
the board is your own points, and the most points win. It was called co-op before, and `#/co-op/123456` still leads to
the same room. The [main README](../../README.md#versus) explains how the players find each other.

If there is room beside the board, it shows during a round what the combo is, what the next one gives, and where the points
have come from so far; in versus also who got how many. Phones only show the score. Replays have the same stats as they were
at that moment, and where there is no room beside the board, such as on a phone, they are in short below it. Replays of
co-op rounds from before that was recorded only have what everyone got together.

The results say who won, and show where the points came from: eggs, area and combos, and also the number of pops, the
highest combo and the biggest area. In versus that's for every player, also for those who left, and for everyone together.
The players are ranked by their points: 1st, 2nd, 3rd and so on, and the same points are the same place. A replay ends
with the same stats as its round.

The last five rounds and the last five puzzles are saved, and can be watched from Replays in the menu or right after the
round. The buttons below the board are like the ones of a video: 5 seconds back (the left key), pause (the select key, or
a click or a tap on the board), 5 seconds forward (the right key), and how fast it goes (the down key). The time bar
fills up from left to right there, and has a handle: drag it to any moment of the round.

The arrow beside the house leads back to where the replay was opened: the list of replays, the bots, or the results of
the round. The menu has the same, for the keyboard and gamepads, and so do the results of a replay. The cancel key goes there
straight away.

## The bots

| | |
|---|---|
| Squaregg Bot | Plans the whole round ahead. It's the strongest |
| Area Bot | Always pops the biggest area there is, and doesn't look any further |
| Combo Bot | Goes for the longest combo it can find from here. When that's over it looks for the next one |

Watch a bot under Maps has one of them play the map from start to end.

At any moment of a replay, Best play (the up key) asks the strongest bot what it would do with this board. The replay
waits, also while you look at other moments with the time bar. On the board are the bot's next moves: the first one is
selected, and the others are numbered. Below it is how many points you made from there, and how many the bot would
make. The select key watches the bot go on from there, and the cancel key goes back to the replay.

In the versus lobby, pressing an open slot puts a bot in it. Every press of the slot brings the next one instead, and
after the last one the slot is open again. The button beside each bot of yours is for how fast that one plays: slow,
normal or fast. A bot plays in the browser of the player who put it there, and is called after its slot, such as Bot 3. It's gone when that player leaves, and when someone
comes to a room where all slots are taken, the last bot makes room for them. Bots also play when nobody else is there, or
without a connection. When somebody [hosts](../../README.md#versus) the round there are no bots.

Bots run outside of the game: as a Web Worker, or on the desktop as a program next to the game. Every bot in a versus room
runs on its own, and otherwise only one of them runs at a time. [`web/bots/bots.json`](../../web/bots/bots.json) says which ones there are, and is built into the game. Ours are
all the same program, which is told how to play. [The protocol](../../docs/bot-protocol.md) explains how to write one.

## Scoring

The scoring system is calculated by
```
score += n_tiles_popped + area_multiplier + combo_multiplier
```

### area_multiplier
The area_multiplier is defined as the number of tiles that area selected takes up.

### combo_multiplier
The combo multiplier will activate and increment `n_combo` if the area selected intersects the previous area selected. The combo value is calculated by
```
combo_multiplier = 2 * n_combo
```
If the selected area does not intersect the previous area, `n_combo` will be set to zero.

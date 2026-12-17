# Squarea_10

![cover](assets/squaregg-chan.png)

Clear tiles in a rectangle that add up to 10.

## Controls

A round lasts 200 seconds. Drag over the tiles with the mouse or click two opposite corners, or use the keyboard or a
gamepad:

| | Keyboard | Gamepad |
|---|---|---|
| Move | Arrow keys | D-pad |
| Start a selection, and again to finish it | Space | South (A / Cross) |
| Cancel the selection | Backspace | East (B / Circle) |

Moving off one side of the board comes back on at the other.

All of these can be changed under Settings in the game, and are saved.

Escape, Start on a gamepad, or ☰ beside the score opens a menu to restart, get a new map, see how to play, and change the
skin and the settings. When there is nothing left to pop, End round goes straight to the results. The round isn't paused
meanwhile, and neither is it while the tab or window is in the background. The house beside the score goes home.

On a phone, drag a finger over the tiles or tap two opposite corners. A second finger cancels the selection. Held upright, the board lies on its side
so that the tiles are bigger; it is still the same map.

When you haven't done anything for 8 seconds, some eggs that add up to 10 shake as a hint, and again every few seconds
until you do. In co-op everyone gets their own hints.

## Maps

Every board is a map with a number from 000000 to 999999, which is shown above it. The same number is the same board for
everyone, also in co-op. Play one by its number under Maps in the menu, or with a link that ends in `#/maps/123456`.
Share copies such a link, and Retry plays the same map again.

## Skins

Skins in the menu changes what the eggs look like, also during a round. It's only for you: in co-op the others keep
theirs, and maps and replays stay the same. Make your own takes a colour for egg 1, one for egg 9 and a pattern, and the
eggs in between get the colours in between. The numbers turn dark or light by themselves so that they can always be read.

To add one, write how it paints a pixel in `src/skins/painted.rs` and list it in `src/skins.rs`. The tests check its
numbers. A skin is saved by its id, so don't change that later.

## Addresses

In the browser every screen has its own address, so back, forward and refreshing work: `#/how-to-play`, `#/maps/123456`,
`#/play/123456`, `#/co-op/123456`, `#/replays`, `#/skins`, `#/skins/own`, `#/settings` and `#/about`. Opening `#/play/123456`
shows that map, ready to start, and `#/skins/galaxy` puts that skin on.

## Co-op and replays

In co-op everyone shares the board, the score and the combos, and sees what the others are pointing at and selecting.
The [main README](../../README.md#co-op) explains how the players find each other.

If there is room beside the board, it shows during a round what the combo is, what the next one gives, and where the points
have come from so far; in co-op also who got how many. Phones only show the score.

The results show where the points came from: eggs, area and combos, and also the number of pops, the highest combo and the
biggest area. In co-op that's for every player, also for those who left, and for everyone together. A replay ends with the
same stats as its round.

The last five rounds are saved, and can be watched from Replays in the menu or right after the round. The select key or
a click makes a replay go faster. The time bar has a handle there: drag it to any moment of the round, or go 5 seconds
to the left (later) or right (earlier) with the keys for those.

## Scoring

The scoring system is calculated by
```
score += n_tiles_popped + area_multiplier + combo_multiplier
```

### area_multiplier
The area_multiplier is defined as the number of tiles that area selected takes up.

### combo_multiplier
The combo mutliplier will activate and increment `n_combo` if the area selected intersects the previous area selected. The combo value is calculated by
```rust
let combo_bonus = match n_combo {
    0..6 => floor(n_combo.pow(1.5)),
    otherwise => n_combo * 2,
};
```
If the selected area does not intersect the previous area, `n_combo` will be set to zero.

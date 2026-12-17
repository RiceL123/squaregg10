# Squarea_10

![cover](assets/squaregg-chan.png)

Clear tiles in a rectangle that add up to 10.

## Controls

A round lasts 200 seconds. Drag over the tiles with the mouse, or use the keyboard or a gamepad:

| | Keyboard | Gamepad |
|---|---|---|
| Move | Arrow keys | D-pad |
| Start a selection, and again to finish it | Space | South (A / Cross) |
| Cancel the selection | Backspace | East (B / Circle) |

All of these can be changed under Settings in the game, and are saved. Escape goes back to the menu.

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

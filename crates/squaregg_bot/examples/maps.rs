//! How many points a bot gets on some maps:
//! `maps <strongest, area or combo> <milliseconds to think> <threads> <map>...`
//!
//! It plays them like in the game: it thinks once, and then a bit more whenever it didn't plan until
//! the end.

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
};

use squaregg_bot::{clock::now, search::Situation, style::Style};
use squaregg_rules::{generate_board, Area, Game, DURATION};

const THINK_AGAIN_MS: f64 = 150.;
/// One in every second.
const MOST_POPS: usize = DURATION.as_secs() as usize;

const USAGE: &str = "maps <strongest, area or combo> <milliseconds to think> <threads> <map>...";

fn main() {
    let mut args = std::env::args().skip(1);
    let style = match args.next().expect(USAGE).as_str() {
        "strongest" => Style::Strongest,
        name => Style::from_name(name).expect(USAGE),
    };
    let numbers: Vec<u32> = args.map(|arg| arg.parse().expect(USAGE)).collect();
    let [think_ms, threads, maps @ ..] = numbers.as_slice() else {
        panic!("{USAGE}");
    };

    let next = AtomicUsize::new(0);
    let total = Mutex::new((0, 0));
    std::thread::scope(|scope| {
        for _ in 0..*threads {
            scope.spawn(|| {
                while let Some(map) = maps.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (score, pops, combo) = play(style, *map, f64::from(*think_ms));
                    println!("{map:06}: {score} with {pops} pops, longest combo {combo}");
                    let mut total = total.lock().unwrap();
                    *total = (total.0 + score, total.1 + combo);
                }
            });
        }
    });
    let (score, combo) = total.into_inner().unwrap();
    let average = |sum: i32| f64::from(sum) / maps.len() as f64;
    let (score, combo) = (average(score), average(combo));
    println!("{score:.0} on average, longest combo {combo:.1}");
}

/// The score, how many pops that took, and the longest combo.
fn play(style: Style, map: u32, mut think_ms: f64) -> (i32, usize, i32) {
    let mut game = Game::new(generate_board(map));
    let (mut pops, mut longest) = (0, 0);
    loop {
        let mut player = style
            .player(Situation {
                board: game.board.clone(),
                last_area: (game.prev_area != Area::default()).then(|| game.prev_area.clone()),
                combo: game.combo,
                pops: MOST_POPS - pops,
            })
            .expect("every map can be played");
        player.think(now() + think_ms);
        think_ms = THINK_AGAIN_MS;

        let line = player.line();
        if line.is_empty() {
            return (game.score, pops, longest);
        }
        for area in line {
            let pop = game.try_pop(&area).expect("it can be popped");
            game.apply(&pop);
            pops += 1;
            longest = longest.max(pop.combo);
        }
    }
}

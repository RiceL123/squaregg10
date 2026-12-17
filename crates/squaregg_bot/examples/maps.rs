//! How many points the bot gets on some maps: `maps <milliseconds to think> <threads> <map>...`

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
};

use squaregg_bot::{
    clock::now,
    search::{Search, Situation},
};
use squaregg_rules::generate_board;

fn main() {
    let numbers: Vec<u32> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().expect("only numbers"))
        .collect();
    let [think_ms, threads, maps @ ..] = numbers.as_slice() else {
        panic!("maps <milliseconds to think> <threads> <map>...");
    };

    let next = AtomicUsize::new(0);
    let total = Mutex::new(0);
    std::thread::scope(|scope| {
        for _ in 0..*threads {
            scope.spawn(|| {
                while let Some(map) = maps.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut search = Search::new(Situation {
                        board: generate_board(*map),
                        last_area: None,
                        combo: 0,
                        pops: usize::MAX,
                    })
                    .expect("every map can be played");
                    let until = now() + f64::from(*think_ms);
                    search.answer_by(until);
                    search.think(until);

                    let (points, pops) = (search.expected(), search.line().len());
                    let sum = points.sum();
                    println!("{map:06}: {sum} with {pops} pops, {points:?}");
                    *total.lock().unwrap() += sum;
                }
            });
        }
    });
    let average = f64::from(total.into_inner().unwrap()) / maps.len() as f64;
    println!("{average:.0} on average");
}

//! The bots for the desktop: reads messages from standard input, one per line, and writes its own to
//! standard output. `squaregg-bot` alone is the strongest, and `squaregg-bot area` and
//! `squaregg-bot combo` are the others.

use std::{
    io::{self, BufRead, Write},
    sync::mpsc,
    thread,
};

use squaregg_bot::{bot::Bot, style::Style};

/// It looks for new messages this often while it thinks.
const THINK_MS: f64 = 15.;

fn main() {
    let style = match std::env::args().nth(1) {
        None => Style::default(),
        Some(name) => Style::from_name(&name).expect("the bots are: area, combo"),
    };
    let (sender, messages) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });

    let mut bot = Bot::new(style);
    say(&[bot.info()]);
    loop {
        let message = match bot.wants_to_think() {
            true => messages.try_recv(),
            false => messages
                .recv()
                .map_err(|_| mpsc::TryRecvError::Disconnected),
        };
        match message {
            Ok(line) if is_quit(&line) => return,
            Ok(line) => say(&bot.receive(&line)),
            Err(mpsc::TryRecvError::Empty) => say(&bot.think(THINK_MS)),
            // nothing more will come, but the game may still wait for an answer
            Err(mpsc::TryRecvError::Disconnected) if bot.wants_to_think() && bot.is_asked() => {
                say(&bot.think(THINK_MS));
            }
            Err(mpsc::TryRecvError::Disconnected) => return,
        }
    }
}

fn is_quit(line: &str) -> bool {
    let message = serde_json::from_str::<serde_json::Value>(line);
    message.is_ok_and(|message| message["type"] == "quit")
}

fn say(messages: &[String]) {
    let mut out = io::stdout().lock();
    for message in messages {
        // nobody may be listening any more
        let _ = writeln!(out, "{message}");
    }
    let _ = out.flush();
}

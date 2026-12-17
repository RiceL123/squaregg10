//! On the desktop a bot is a program next to the game's own, which reads and writes lines.

use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};

use bevy::prelude::*;

use super::{Bot, Heard, Link, ToBot, NOT_LOADED};

pub fn open_link(mut bot: NonSendMut<Bot>) {
    let Some(who) = bot.who.filter(|_| bot.link.is_none()) else {
        return;
    };
    let [name, arguments @ ..] = who.program.as_slice() else {
        return bot.give_up(NOT_LOADED);
    };
    let program = std::env::current_exe().map(|game| game.with_file_name(name));
    match program.and_then(|program| ProgramLink::open(Command::new(program).args(arguments))) {
        Ok(link) => bot.link = Some(Box::new(link)),
        Err(_) => bot.give_up(NOT_LOADED),
    }
}

struct ProgramLink {
    program: Child,
    /// Reading and writing can take any time, so that happens on threads.
    lines: Sender<String>,
    heard: Receiver<Heard>,
}

impl ProgramLink {
    fn open(command: &mut Command) -> io::Result<Self> {
        let mut program = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let (lines, to_write) = channel::<String>();
        let (hear, heard) = channel();

        if let (Some(mut input), Some(output)) = (program.stdin.take(), program.stdout.take()) {
            thread::spawn(move || {
                for line in to_write {
                    if writeln!(input, "{line}").is_err() {
                        return;
                    }
                }
            });
            thread::spawn(move || {
                let lines = BufReader::new(output).lines().map_while(Result::ok);
                for heard in lines.map(Heard::Message).chain([Heard::Gone]) {
                    if hear.send(heard).is_err() {
                        return;
                    }
                }
            });
        }
        Ok(Self {
            program,
            lines,
            heard,
        })
    }
}

impl Link for ProgramLink {
    fn say(&mut self, message: &ToBot) {
        if let Ok(line) = serde_json::to_string(message) {
            // if it's gone, hear says so
            let _ = self.lines.send(line);
        }
    }

    fn hear(&mut self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }
}

impl Drop for ProgramLink {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn a_program_hears_lines_and_answers_with_lines() {
        let mut shell = Command::new("sh");
        shell.args(["-c", "echo hello; read line; echo \"$line\""]);
        let mut link = ProgramLink::open(&mut shell).unwrap();
        link.say(&ToBot::Stop);

        let mut said = Vec::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            match link.hear() {
                Some(Heard::Message(line)) => said.push(line),
                Some(Heard::Gone) => break,
                None => thread::sleep(Duration::from_millis(5)),
            }
        }
        assert_eq!(said, ["hello", r#"{"type":"stop"}"#]);
        assert!(ProgramLink::open(&mut Command::new("./no-such-bot")).is_err());
    }
}

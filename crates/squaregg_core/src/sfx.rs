//! Sound effects, synthesized at startup so there are no files to ship. The synth follows the one
//! in riceltris.

use std::f32::consts::TAU;

use bevy::{
    audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume},
    prelude::*,
};

pub fn sfx_plugin(app: &mut App) {
    app.add_message::<Sfx>()
        .add_systems(Startup, synthesize)
        .add_systems(PostUpdate, play);
}

#[derive(Message, Clone, Copy, Debug)]
pub enum Sfx {
    /// The selection moved to another button.
    Move,
    /// A button was pressed.
    Select,
    Countdown,
    Go,
    Pop,
    /// Higher for every pop in a row.
    Combo(i32),
    /// The selected tiles don't add up to 10.
    Miss,
    /// One of the last seconds went by.
    Hurry,
    TimeUp,
    /// There are enough points for a puzzle.
    Solved,
}

const SAMPLE_RATE: u32 = 44_100;
const VOLUME: Volume = Volume::Linear(0.6);
const MAX_COMBO_SEMITONES: i32 = 15;

#[derive(Resource)]
struct Sounds {
    step: Handle<AudioSource>,
    select: Handle<AudioSource>,
    countdown: Handle<AudioSource>,
    go: Handle<AudioSource>,
    pop: Handle<AudioSource>,
    combo: Handle<AudioSource>,
    miss: Handle<AudioSource>,
    hurry: Handle<AudioSource>,
    time_up: Handle<AudioSource>,
    solved: Handle<AudioSource>,
}

/// A note that glides between two pitches and dies away. `square` mixes a sine with a square wave.
struct Tone {
    at: f32,
    secs: f32,
    hz: (f32, f32),
    amp: f32,
    decay: f32,
    square: f32,
}

fn synthesize(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut sound = |tones: &[Tone]| {
        sources.add(AudioSource {
            bytes: wav(&render(tones)).into(),
        })
    };
    let note = |at, secs, hz, amp, decay, square| Tone {
        at,
        secs,
        hz: (hz, hz),
        amp,
        decay,
        square,
    };

    commands.insert_resource(Sounds {
        step: sound(&[Tone {
            at: 0.,
            secs: 0.04,
            hz: (900., 1200.),
            amp: 0.16,
            decay: 70.,
            square: 0.2,
        }]),
        select: sound(&[
            note(0., 0.09, 660., 0.2, 25., 0.3),
            note(0.06, 0.14, 990., 0.2, 18., 0.3),
        ]),
        countdown: sound(&[note(0., 0.15, 660., 0.3, 14., 0.)]),
        go: sound(&[note(0., 0.35, 1320., 0.3, 7., 0.1)]),
        // a hollow "pok", like tapping an egg, with a bright ring behind it
        pop: sound(&[
            Tone {
                at: 0.,
                secs: 0.1,
                hz: (340., 900.),
                amp: 0.5,
                decay: 28.,
                square: 0.05,
            },
            note(0.03, 0.25, 1046.5, 0.14, 12., 0.2),
        ]),
        combo: sound(&[
            note(0.06, 0.22, 659.25, 0.25, 12., 0.5),
            note(0.06, 0.22, 988.9, 0.08, 14., 0.),
        ]),
        miss: sound(&[Tone {
            at: 0.,
            secs: 0.12,
            hz: (190., 130.),
            amp: 0.35,
            decay: 22.,
            square: 0.3,
        }]),
        hurry: sound(&[note(0., 0.1, 880., 0.22, 22., 0.5)]),
        time_up: sound(&[
            note(0., 0.5, 523.25, 0.2, 4., 0.4),
            note(0.1, 0.5, 659.25, 0.2, 4., 0.4),
            note(0.2, 0.5, 784., 0.2, 4., 0.4),
            note(0.3, 0.7, 1046.5, 0.22, 3., 0.4),
        ]),
        solved: sound(&[
            note(0.1, 0.12, 784., 0.2, 12., 0.4),
            note(0.2, 0.12, 784., 0.2, 12., 0.4),
            note(0.3, 0.3, 1046.5, 0.2, 6., 0.4),
            note(0.45, 0.8, 1318.5, 0.22, 4., 0.4),
            note(0.45, 0.8, 1568., 0.12, 4., 0.2),
        ]),
    });
}

fn play(
    mut commands: Commands,
    mut queue: MessageReader<Sfx>,
    sounds: Res<Sounds>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut unlocked: Local<bool>,
) {
    // Browsers stay silent until the first click or key press. Anything played before that would
    // pile up and go off all at once.
    if cfg!(target_arch = "wasm32") && !*unlocked {
        *unlocked = keys.get_just_pressed().len() + mouse.get_just_pressed().len() > 0;
        if !*unlocked {
            queue.clear();
            return;
        }
    }

    for sfx in queue.read() {
        let (sound, semitones) = match *sfx {
            Sfx::Move => (&sounds.step, 0),
            Sfx::Select => (&sounds.select, 0),
            Sfx::Countdown => (&sounds.countdown, 0),
            Sfx::Go => (&sounds.go, 0),
            Sfx::Pop => (&sounds.pop, 0),
            Sfx::Combo(n) => (&sounds.combo, n.min(MAX_COMBO_SEMITONES)),
            Sfx::Miss => (&sounds.miss, 0),
            Sfx::Hurry => (&sounds.hurry, 0),
            Sfx::TimeUp => (&sounds.time_up, 0),
            Sfx::Solved => (&sounds.solved, 0),
        };
        commands.spawn((
            AudioPlayer(sound.clone()),
            PlaybackSettings::DESPAWN
                .with_volume(VOLUME)
                .with_speed(2f32.powf(semitones as f32 / 12.)),
        ));
    }
}

fn render(tones: &[Tone]) -> Vec<f32> {
    let rate = SAMPLE_RATE as f32;
    let secs = tones.iter().map(|t| t.at + t.secs).fold(0., f32::max);
    let mut out = vec![0.; (secs * rate) as usize];

    for tone in tones {
        let start = (tone.at * rate) as usize;
        let length = (tone.secs * rate) as usize;
        let mut phase = 0f32;
        for (i, sample) in out.iter_mut().skip(start).take(length).enumerate() {
            let t = i as f32 / rate;
            let progress = i as f32 / length as f32;
            let hz = tone.hz.0 + (tone.hz.1 - tone.hz.0) * progress;
            phase = (phase + hz / rate).fract();

            let sine = (phase * TAU).sin();
            let square = if phase < 0.5 { 0.5 } else { -0.5 };
            let attack = (t / 0.003).min(1.);
            let envelope = attack * (-t * tone.decay).exp() * (1. - progress).powf(0.3);
            *sample += tone.amp * envelope * (sine * (1. - tone.square) + square * tone.square);
        }
    }

    out
}

/// 16-bit mono PCM in a WAV container, which is what Bevy's audio decoder takes.
fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend(b"RIFF");
    out.extend((36 + data_len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // channels
    out.extend(SAMPLE_RATE.to_le_bytes());
    out.extend((SAMPLE_RATE * 2).to_le_bytes()); // bytes per second
    out.extend(2u16.to_le_bytes()); // bytes per frame
    out.extend(16u16.to_le_bytes()); // bits per sample
    out.extend(b"data");
    out.extend(data_len.to_le_bytes());
    for sample in samples {
        out.extend(((sample.tanh() * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

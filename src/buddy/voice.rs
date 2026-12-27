//! What the helper says, and playing it.
//!
//! The lines were recorded once and are part of the app, so nothing has to be installed and it
//! works without the internet. `scripts/voice.py` makes them.

use super::mood::Mood;
use serde::{Deserialize, Serialize};
use std::{
    io::Cursor,
    sync::{Arc, LazyLock},
};

static LINES: LazyLock<Vec<(String, String, String)>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/buddy/lines.json")).unwrap_or_default()
});
static VOICE: &[u8] = include_bytes!("../../assets/buddy/voice.pack");

/// How loud the helper talks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Volume {
    Off,
    Quiet,
    #[default]
    Normal,
    Loud,
}

impl Volume {
    pub const ALL: [Volume; 4] = [Volume::Off, Volume::Quiet, Volume::Normal, Volume::Loud];

    fn factor(self) -> f32 {
        match self {
            Volume::Off => 0.0,
            Volume::Quiet => 0.35,
            Volume::Normal => 0.8,
            Volume::Loud => 1.6,
        }
    }
}

impl std::fmt::Display for Volume {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

/// Something the helper can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub name: &'static str,
    pub mood: Mood,
    pub text: &'static str,
    number: usize,
}

impl Line {
    pub fn find(name: &str) -> Option<Line> {
        let number = LINES.iter().position(|(n, _, _)| n == name)?;
        let (name, mood, text) = &LINES[number];
        let mood = Mood::ALL
            .into_iter()
            .find(|m| format!("{m:?}") == *mood)
            .unwrap_or_default();
        Some(Line {
            name,
            mood,
            text,
            number,
        })
    }

    /// All lines whose name starts like this.
    pub fn all(start: &str) -> Vec<Line> {
        let names = LINES.iter().map(|(name, _, _)| name);
        names
            .filter(|n| n.starts_with(start))
            .filter_map(|n| Line::find(n))
            .collect()
    }

    /// How long it takes to read the text, in seconds.
    pub fn reading_time(&self) -> f32 {
        1.5 + self.text.split_whitespace().count() as f32 * 0.3
    }

    fn recording(&self) -> Option<&'static [u8]> {
        let mut rest = VOICE;
        for _ in 0..self.number {
            let (size, after) = rest.split_first_chunk::<4>()?;
            rest = after.get(u32::from_le_bytes(*size) as usize..)?;
        }
        let (size, after) = rest.split_first_chunk::<4>()?;
        after.get(..u32::from_le_bytes(*size) as usize)
    }

    /// Unpacks the recording.
    pub fn sound(&self) -> Option<Sound> {
        let mut reader =
            lewton::inside_ogg::OggStreamReader::new(Cursor::new(self.recording()?)).ok()?;
        let mut samples = Vec::new();
        while let Ok(Some(more)) = reader.read_dec_packet_itl() {
            samples.extend(more);
        }
        Some(Sound {
            samples,
            rate: reader.ident_hdr.audio_sample_rate,
        })
    }
}

/// Sound with one channel.
pub struct Sound {
    samples: Vec<i16>,
    rate: u32,
}

impl Sound {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }

    /// How loud each of the 25 parts of a second is, to move the mouth.
    pub fn loudness(&self) -> Arc<[u8]> {
        let part = (self.rate / 25).max(1) as usize;
        self.samples
            .chunks(part)
            .map(|part| {
                let power: f32 = part.iter().map(|s| (f32::from(*s) / 32768.0).powi(2)).sum();
                let loud = (power / part.len() as f32).sqrt() / 0.24;
                (loud.min(1.0) * 255.0) as u8
            })
            .collect()
    }

    /// The sound as a WAV file, which every system can play.
    fn wav(&self, volume: Volume) -> Vec<u8> {
        let size = self.samples.len() as u32 * 2;
        let mut file = Vec::with_capacity(size as usize + 44);
        file.extend(b"RIFF");
        file.extend((size + 36).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        // Plain numbers, one channel.
        file.extend(1u16.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(self.rate.to_le_bytes());
        file.extend((self.rate * 2).to_le_bytes());
        file.extend(2u16.to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend(size.to_le_bytes());
        for sample in &self.samples {
            let loud = f32::from(*sample) / 32768.0 * volume.factor();
            // Soft peaks instead of a crackle.
            let sample = (loud.tanh() * 32000.0) as i16;
            file.extend(sample.to_le_bytes());
        }
        file
    }
}

/// Plays one sound at a time. A new one stops the old one, and so does dropping it.
#[derive(Default)]
pub struct Player {
    now: Option<os::Playing>,
}

impl Player {
    /// Returns whether it can be heard. Some Linux computers have no program that plays sounds.
    pub fn play(&mut self, sound: &Sound, volume: Volume) -> bool {
        self.stop();
        if volume != Volume::Off {
            self.now = os::play(sound.wav(volume));
        }
        self.now.is_some()
    }

    pub fn stop(&mut self) {
        self.now = None;
    }
}

#[cfg(windows)]
mod os {
    use std::ptr::null;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    /// Windows reads the sound from here while it plays.
    pub struct Playing(#[expect(dead_code, reason = "Windows uses it")] Vec<u8>);

    pub fn play(wav: Vec<u8>) -> Option<Playing> {
        let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
        // SAFETY: with SND_MEMORY the pointer leads to a complete WAV file. It stays there until
        // `Playing` is dropped, which stops the sound first. Moving a `Vec` doesn't move its data.
        let works = unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), flags) };
        (works != 0).then_some(Playing(wav))
    }

    impl Drop for Playing {
        fn drop(&mut self) {
            // SAFETY: without a name this only stops the sound that is playing.
            unsafe { PlaySoundW(null(), std::ptr::null_mut(), 0) };
        }
    }
}

#[cfg(unix)]
mod os {
    use std::{
        fs,
        path::PathBuf,
        process::{Child, Command, Stdio},
    };

    /// Programs that play a WAV file. Nearly every system has one of them.
    const PROGRAMS: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("afplay", &[])]
    } else {
        &[
            ("pw-play", &[]),
            ("paplay", &[]),
            ("aplay", &["-q"]),
            ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
        ]
    };

    pub struct Playing {
        program: Child,
        file: PathBuf,
    }

    pub fn play(wav: Vec<u8>) -> Option<Playing> {
        let file = std::env::temp_dir().join(format!("pista-local-ai-{}.wav", std::process::id()));
        // A file that is already there could be somebody else's link to another place.
        let _ = fs::remove_file(&file);
        let mut new = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .ok()?;
        std::io::Write::write_all(&mut new, &wav).ok()?;
        for (program, arguments) in PROGRAMS {
            let started = Command::new(program)
                .args(*arguments)
                .arg(&file)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            if let Ok(program) = started {
                return Some(Playing { program, file });
            }
        }
        let _ = fs::remove_file(&file);
        None
    }

    impl Drop for Playing {
        fn drop(&mut self) {
            let _ = self.program.kill();
            let _ = self.program.wait();
            let _ = fs::remove_file(&self.file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_a_recording_that_fits() {
        assert!(LINES.len() > 80);
        for (name, mood, text) in LINES.iter() {
            let line = Line::find(name).unwrap();
            assert_eq!(format!("{:?}", line.mood), *mood, "{name}");
            let sound = line
                .sound()
                .unwrap_or_else(|| panic!("{name} has no sound"));
            // If somebody changes a line and forgets to record it again, the length is wrong.
            let words = text.split_whitespace().count() as f32;
            let speed = words / sound.seconds();
            assert!(
                (0.5..6.5).contains(&speed),
                "{name}: {speed} words a second"
            );
            assert!(
                sound.loudness().iter().any(|l| *l > 120),
                "{name} is silent"
            );
        }
    }

    #[test]
    fn a_wav_file_is_complete() {
        let sound = Sound {
            samples: vec![0, 1000, -1000],
            rate: 24000,
        };
        let wav = sound.wav(Volume::Normal);
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav[4..8], 42u32.to_le_bytes());
    }
}

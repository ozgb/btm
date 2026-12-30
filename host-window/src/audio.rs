//! The audio output: the mixer behind a device of the system (through `cpal`), or behind a clock while there is none. A device
//! that fails for good is left, and the system's default output is opened again until one plays.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::mixer::Mixer;

/// The rate the mixer runs at when there has been no device.
const SILENT_RATE: u32 = 44100;

/// The time between tries to open a device, and how long one plays before the log says the sound is back.
const RETRY: Duration = Duration::from_secs(1);

/// The time to the first try after a device that had played for a while is lost: the system may still be moving its default.
const FIRST_RETRY: Duration = Duration::from_millis(200);

pub struct Audio {
    pub mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
}

/// Called after a render in which a music play ended; the host queues `MEDIA_NOTIFY` from it.
pub type OnMusicEnd = Arc<dyn Fn() + Send + Sync>;

fn lock(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|e| e.into_inner())
}

fn render_into(mixer: &Mutex<Mixer>, out: &mut [i16], on_end: &OnMusicEnd) {
    let ended = {
        let mut m = lock(mixer);
        let frames = out.len() / 2;
        m.render(out, frames)
    };
    if ended {
        on_end();
    }
}

impl Audio {
    /// Start the mixer thread. The device is the system's default output; while there is none (or after one fails) a clock runs
    /// the mixer and its output is discarded.
    pub fn start(on_end: OnMusicEnd) -> Audio {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Arc<Mutex<Mixer>>>();
        let stop2 = stop.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || audio_thread(tx, stop2, on_end))
            .expect("audio thread");
        let mixer = rx.recv().expect("the audio thread makes the mixer");
        Audio { mixer, stop }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// What the audio thread asks of the system.
trait Output {
    type Device: Playing;
    /// The system's default output, ready to play the mixer. The mixer is not held while it opens.
    fn open(&mut self) -> Result<Self::Device, String>;
    /// The time since the thread started.
    fn now(&mut self) -> Duration;
    fn log(&mut self, line: &str);
}

/// An open device.
trait Playing {
    fn rate(&self) -> u32;
    /// Start the sound; the mixer has the device's rate by now.
    fn play(&mut self) -> Result<(), String>;
    /// Why the device is lost, once it is.
    fn failure(&self) -> Option<String>;
}

/// The devices of the system, through `cpal`.
struct System {
    mixer: Arc<Mutex<Mixer>>,
    on_end: OnMusicEnd,
    started: Instant,
}

struct Device {
    /// The stream plays while this is held.
    stream: cpal::Stream,
    rate: u32,
    failure: Arc<OnceLock<String>>,
}

/// An error of a stream. After an underrun, a move to another device by the system or a refused real-time priority the stream
/// goes on; any other error loses the device, and the first one is why.
fn stream_error(failure: &OnceLock<String>, e: cpal::Error) {
    use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    if !matches!(e.kind(), Xrun | DeviceChanged | RealtimeDenied) {
        let _ = failure.set(e.to_string());
    }
}

impl Playing for Device {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn play(&mut self) -> Result<(), String> {
        self.stream.play().map_err(|e| e.to_string())
    }

    fn failure(&self) -> Option<String> {
        self.failure.get().cloned()
    }
}

impl Output for System {
    type Device = Device;

    fn open(&mut self) -> Result<Device, String> {
        open_device(&self.mixer, &self.on_end)
    }

    fn now(&mut self) -> Duration {
        self.started.elapsed()
    }

    fn log(&mut self, line: &str) {
        crate::state::log_line(line);
    }
}

fn open_device(mixer: &Arc<Mutex<Mixer>>, on_end: &OnMusicEnd) -> Result<Device, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no audio output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let failure = Arc::new(OnceLock::new());
    let f2 = failure.clone();
    let err_fn = move |e: cpal::Error| stream_error(&f2, e);
    let (m, e) = (mixer.clone(), on_end.clone());
    let mut scratch: Vec<i16> = Vec::new();
    // The first two channels of the device carry the sound; a device with one takes the mix of both.
    let fill = move |frames: usize, scratch: &mut Vec<i16>| {
        scratch.resize(frames * 2, 0);
        render_into(&m, scratch, &e);
    };
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                let frames = data.len() / channels;
                fill(frames, &mut scratch);
                for (i, f) in data.chunks_exact_mut(channels).enumerate() {
                    let (l, r) = (
                        scratch[i * 2] as f32 / 32768.0,
                        scratch[i * 2 + 1] as f32 / 32768.0,
                    );
                    write_frame(f, l, r);
                }
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config,
            move |data: &mut [i16], _| {
                let frames = data.len() / channels;
                fill(frames, &mut scratch);
                for (i, f) in data.chunks_exact_mut(channels).enumerate() {
                    write_frame(f, scratch[i * 2], scratch[i * 2 + 1]);
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("the device's sample format {other} is not taken")),
    }
    .map_err(|e| e.to_string())?;
    Ok(Device {
        stream,
        rate,
        failure,
    })
}

fn write_frame<T: Copy + Default + MixMono>(f: &mut [T], l: T, r: T) {
    if f.len() == 1 {
        f[0] = T::mono(l, r);
        return;
    }
    f[0] = l;
    f[1] = r;
    for x in f.iter_mut().skip(2) {
        *x = T::default();
    }
}

trait MixMono {
    fn mono(l: Self, r: Self) -> Self;
}

impl MixMono for f32 {
    fn mono(l: f32, r: f32) -> f32 {
        (l + r) * 0.5
    }
}

impl MixMono for i16 {
    fn mono(l: i16, r: i16) -> i16 {
        ((l as i32 + r as i32) / 2) as i16
    }
}

/// The frames the clock renders in one step when `due` are owed: after a stall it catches up, in steps of 50 ms at most so that
/// the mixer is not held for long (the music clock runs as if the sound were heard).
fn pass_frames(due: u64, rate: u32) -> usize {
    due.min((rate as u64 / 20).max(1)) as usize
}

/// The clock that carries the mixer while no device does: from `from` it owes `rate` frames a second, `done` of them rendered.
struct Clock {
    rate: u32,
    from: Duration,
    done: u64,
}

impl Clock {
    fn new(rate: u32, from: Duration) -> Clock {
        Clock {
            rate,
            from,
            done: 0,
        }
    }
}

/// The audio thread's state. `mixer.rate` is written here only: a device's when it starts, and kept when it is lost.
struct Session<O: Output> {
    output: O,
    mixer: Arc<Mutex<Mixer>>,
    on_end: OnMusicEnd,
    stop: Arc<AtomicBool>,
    /// The device that plays, and since when.
    device: Option<(O::Device, Duration)>,
    /// `None` while a device plays, and before the first try.
    clock: Option<Clock>,
    next_try: Duration,
    /// The log says that there is no sound: no more is said until a device has stayed.
    told: bool,
    scratch: Vec<i16>,
}

impl<O: Output> Session<O> {
    fn new(output: O, mixer: Arc<Mutex<Mixer>>, on_end: OnMusicEnd, stop: Arc<AtomicBool>) -> Self {
        Session {
            output,
            mixer,
            on_end,
            stop,
            device: None,
            clock: None,
            next_try: Duration::ZERO,
            told: false,
            scratch: Vec::new(),
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn run(mut self) {
        while !self.stopped() {
            self.step();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn step(&mut self) {
        let now = self.output.now();
        if let Some((device, since)) = &self.device {
            let up = now.saturating_sub(*since);
            let Some(why) = device.failure() else {
                if self.told && up >= RETRY {
                    self.output.log("the sound is back");
                    self.told = false;
                }
                return;
            };
            if !self.told {
                self.output.log(&format!(
                    "the audio device failed: {why}; the sound goes on with no device until one opens"
                ));
                self.told = true;
            }
            self.device = None;
            let rate = lock(&self.mixer).rate;
            self.clock = Some(Clock::new(rate, now));
            // A device that fails as soon as it opens is not tried again at once.
            self.next_try = now + if up >= RETRY { FIRST_RETRY } else { RETRY };
        }
        if now >= self.next_try {
            self.try_open();
        }
        self.run_clock();
    }

    fn try_open(&mut self) {
        let tried = self.output.now();
        let opened = self.output.open().and_then(|mut device| {
            // The clock makes up the time the open took, and the device goes on from there.
            self.run_clock();
            if self.stopped() {
                return Ok(None);
            }
            let before = std::mem::replace(&mut lock(&self.mixer).rate, device.rate());
            if let Err(e) = device.play() {
                lock(&self.mixer).rate = before;
                return Err(e);
            }
            Ok(Some(device))
        });
        let now = self.output.now();
        match opened {
            Ok(Some(device)) => {
                self.device = Some((device, now));
                self.clock = None;
            }
            Ok(None) => {}
            Err(e) => {
                if !self.told {
                    self.output.log(&format!("no sound: {e}"));
                    self.told = true;
                }
                if self.clock.is_none() {
                    let rate = lock(&self.mixer).rate;
                    self.clock = Some(Clock::new(rate, tried));
                }
                self.next_try = now + RETRY;
            }
        }
    }

    /// Render what the clock owes, if it runs; the output is discarded.
    fn run_clock(&mut self) {
        let now = self.output.now();
        let Some(clock) = &mut self.clock else {
            return;
        };
        let due = (now.saturating_sub(clock.from).as_secs_f64() * clock.rate as f64) as u64;
        while clock.done < due && !self.stop.load(Ordering::SeqCst) {
            let frames = pass_frames(due - clock.done, clock.rate);
            clock.done += frames as u64;
            self.scratch.resize(frames * 2, 0);
            render_into(&self.mixer, &mut self.scratch, &self.on_end);
            // The mixer lock is not fair: a long catch-up leaves it between passes, so that the slots that take it get in.
            if clock.done < due {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

fn audio_thread(tx: mpsc::Sender<Arc<Mutex<Mixer>>>, stop: Arc<AtomicBool>, on_end: OnMusicEnd) {
    let mixer = Arc::new(Mutex::new(Mixer::new(SILENT_RATE)));
    let _ = tx.send(mixer.clone());
    spawn_ahead(mixer.clone(), stop.clone());
    let system = System {
        mixer: mixer.clone(),
        on_end: on_end.clone(),
        started: Instant::now(),
    };
    Session::new(system, mixer, on_end, stop).run();
}

/// Opens the next track of a music play before the mixer reaches it, with the mixer released while it opens.
fn spawn_ahead(mixer: Arc<Mutex<Mixer>>, stop: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new()
        .name("music-ahead".into())
        .spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                let want = mixer
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .music
                    .wants_ahead();
                if let Some((k, data, epoch)) = want {
                    let src = crate::music::Source::open(data, 0);
                    mixer
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .music
                        .put_ahead(k, src, epoch);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_stall_is_rendered_in_steps_and_none_of_it_is_dropped() {
        assert_eq!(pass_frames(441, 44100), 441);
        assert_eq!(pass_frames(0, 44100), 0);
        assert_eq!(pass_frames(u64::MAX / 2, 44100), 2205);
        let (mut owed, mut rendered) = (44100u64 * 3, 0u64);
        while owed > 0 {
            let n = pass_frames(owed, 44100) as u64;
            owed -= n;
            rendered += n;
        }
        assert_eq!(rendered, 44100 * 3);
    }

    use crate::music;
    use std::sync::atomic::AtomicUsize;

    /// The time, the devices and the log of a test.
    #[derive(Default)]
    struct World {
        now: Duration,
        /// The rate of the default device, when there is one.
        device: Option<u32>,
        /// The next device refuses to play.
        refuses: bool,
        /// Why the device that was opened last is lost.
        failure: Arc<OnceLock<String>>,
        tries: usize,
        played: usize,
        log: Vec<String>,
        /// The audio is stopped while the device opens.
        stop_in_open: Option<Arc<AtomicBool>>,
    }

    struct Fake(Arc<Mutex<World>>);

    struct FakeDevice {
        rate: u32,
        failure: Arc<OnceLock<String>>,
        world: Arc<Mutex<World>>,
    }

    impl Output for Fake {
        type Device = FakeDevice;

        fn open(&mut self) -> Result<FakeDevice, String> {
            let mut w = self.0.lock().unwrap();
            w.tries += 1;
            if let Some(stop) = &w.stop_in_open {
                stop.store(true, Ordering::SeqCst);
            }
            let rate = w.device.ok_or("no audio output device")?;
            w.failure = Arc::new(OnceLock::new());
            Ok(FakeDevice {
                rate,
                failure: w.failure.clone(),
                world: self.0.clone(),
            })
        }

        fn now(&mut self) -> Duration {
            self.0.lock().unwrap().now
        }

        fn log(&mut self, line: &str) {
            self.0.lock().unwrap().log.push(line.into());
        }
    }

    impl Playing for FakeDevice {
        fn rate(&self) -> u32 {
            self.rate
        }

        fn play(&mut self) -> Result<(), String> {
            let mut w = self.world.lock().unwrap();
            if w.refuses {
                return Err("it does not play".into());
            }
            w.played += 1;
            Ok(())
        }

        fn failure(&self) -> Option<String> {
            self.failure.get().cloned()
        }
    }

    struct Rig {
        session: Session<Fake>,
        world: Arc<Mutex<World>>,
        ends: Arc<AtomicUsize>,
    }

    impl Rig {
        fn new(device: Option<u32>) -> Rig {
            let world = Arc::new(Mutex::new(World {
                device,
                ..World::default()
            }));
            let ends = Arc::new(AtomicUsize::new(0));
            let e2 = ends.clone();
            let on_end: OnMusicEnd = Arc::new(move || {
                e2.fetch_add(1, Ordering::SeqCst);
            });
            let session = Session::new(
                Fake(world.clone()),
                Arc::new(Mutex::new(Mixer::new(SILENT_RATE))),
                on_end,
                Arc::new(AtomicBool::new(false)),
            );
            Rig {
                session,
                world,
                ends,
            }
        }

        fn world(&self) -> MutexGuard<'_, World> {
            self.world.lock().unwrap()
        }

        fn rate(&self) -> u32 {
            lock(&self.session.mixer).rate
        }

        fn playing(&self) -> bool {
            self.session.device.is_some()
        }

        /// Let `ms` of time pass in steps of 100 ms; a device that plays takes its frames as its callback would.
        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 100 {
                self.world().now += Duration::from_millis(100);
                let plays = self
                    .session
                    .device
                    .as_ref()
                    .is_some_and(|(d, _)| d.failure().is_none());
                if plays {
                    let mut out = vec![0; self.rate() as usize / 10 * 2];
                    render_into(&self.session.mixer, &mut out, &self.session.on_end);
                }
                self.session.step();
            }
        }

        fn lose(&mut self) {
            let gone = cpal::Error::new(cpal::ErrorKind::StreamInvalidated);
            stream_error(&self.world().failure, gone);
        }

        /// Play one track of silent MPEG frames, about `seconds` long.
        fn play_track(&mut self, seconds: usize) {
            let mut frame = vec![0xFF, 0xFB, 0x90, 0x00];
            frame.resize(417, 0);
            let data: Vec<u8> = frame.repeat(seconds * 44100 / 1152);
            let length_ms = music::mp3_length_ms(&data);
            let data = Arc::new(data);
            let mut m = lock(&self.session.mixer);
            m.music.open(vec![music::Track { data, length_ms }]);
            let (from, to) = m.music.plan_tracks(1, 0).unwrap();
            let (k, at, data, epoch) = m.music.prepare(from);
            let source = music::Source::open(data, at).unwrap();
            assert!(m.music.commit(k, source, from, to, epoch));
        }

        fn position(&self) -> i32 {
            lock(&self.session.mixer).music.position()
        }
    }

    #[test]
    fn a_lost_device_is_opened_again_and_the_music_goes_on_to_one_end() {
        let mut rig = Rig::new(Some(44100));
        rig.session.step();
        rig.play_track(10);
        rig.pass(2000);
        assert!(
            (1950..=2050).contains(&rig.position()),
            "{}",
            rig.position()
        );

        rig.world().device = None;
        rig.lose();
        rig.pass(3000);
        assert!(!rig.playing());
        assert!(
            (4850..=5050).contains(&rig.position()),
            "{}",
            rig.position()
        );

        rig.world().device = Some(48000);
        rig.pass(2500);
        assert!(rig.playing());
        assert_eq!(rig.rate(), 48000);
        assert!(
            (7300..=7550).contains(&rig.position()),
            "{}",
            rig.position()
        );
        assert_eq!(rig.ends.load(Ordering::SeqCst), 0);

        rig.pass(5000);
        assert_eq!(rig.ends.load(Ordering::SeqCst), 1);
        let log = rig.world().log.clone();
        assert_eq!(log.len(), 2, "{log:?}");
    }

    #[test]
    fn with_no_device_at_the_start_one_is_found_later_at_a_calm_pace_and_one_line_each() {
        let mut rig = Rig::new(None);
        rig.session.step();
        rig.play_track(3);
        rig.pass(20_000);
        assert!(
            (19..=21).contains(&rig.world().tries),
            "{}",
            rig.world().tries
        );
        assert_eq!(rig.world().log, ["no sound: no audio output device"]);
        assert_eq!(rig.rate(), SILENT_RATE);
        assert_eq!(rig.ends.load(Ordering::SeqCst), 1);

        // It opens but does not play: the rate stays the clock's.
        rig.world().device = Some(22050);
        rig.world().refuses = true;
        rig.pass(3000);
        assert!(!rig.playing());
        assert_eq!(rig.rate(), SILENT_RATE);
        assert_eq!(rig.world().log.len(), 1);

        rig.world().refuses = false;
        rig.pass(3000);
        assert!(rig.playing());
        assert_eq!(rig.rate(), 22050);
        assert_eq!(rig.world().log[1..], ["the sound is back"]);
        assert_eq!(rig.ends.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_device_that_fails_as_soon_as_it_opens_fills_neither_the_log_nor_the_time() {
        let mut rig = Rig::new(Some(44100));
        rig.session.step();
        rig.pass(2000);
        for _ in 0..100 {
            rig.lose();
            rig.pass(100);
        }
        assert!(rig.world().tries <= 12, "{}", rig.world().tries);
        assert_eq!(rig.world().log.len(), 1);
    }

    #[test]
    fn an_underrun_changes_nothing() {
        let mut rig = Rig::new(Some(44100));
        rig.session.step();
        for kind in [
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
        ] {
            stream_error(&rig.world().failure, cpal::Error::new(kind));
        }
        rig.pass(3000);
        assert!(rig.playing());
        assert_eq!(rig.world().tries, 1);
        assert!(rig.world().log.is_empty());
        stream_error(
            &rig.world().failure,
            cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable),
        );
        rig.pass(100);
        assert!(!rig.playing());
    }

    #[test]
    fn a_stop_while_a_device_opens_starts_no_sound() {
        let mut rig = Rig::new(None);
        rig.session.step();
        let stop = rig.session.stop.clone();
        {
            let mut w = rig.world();
            w.device = Some(44100);
            w.stop_in_open = Some(stop);
        }
        rig.pass(1000);
        let tries = rig.world().tries;
        let played = rig.world().played;
        assert_eq!((tries, played), (2, 0));
        rig.session.run();
    }
}

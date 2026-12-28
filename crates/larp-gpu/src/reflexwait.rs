//! The wait before a game tick, by how far the game runs ahead of the card
//! (`LARP_REFLEX_WAIT`).
//!
//! What counts is the time from a tick's begin until the card is done with
//! the frame before it: the distance ([`Ahead`]). The driver's own Reflex
//! sleep holds it at about 21 ms in the city (RTX 5090, frames of 22 to
//! 27 ms). The title's submit thread takes almost as long for a frame as the
//! card does, so the card then catches up with it and stands idle 4 ms a
//! frame. Without any wait the distance is 45 ms: the title's threads are
//! more than a frame ahead of each other, the card idles 1 ms, the input is
//! 20 ms older, and characters' hair flashes (2026-12-24; why is not known).
//!
//! `card` holds the distance at `LARP_REFLEX_AHEAD` milliseconds: from the
//! driver's report of each finished frame it foresees when the card will be
//! done with all that is under way, and starts the tick that much earlier;
//! what the reports say of the distance corrects it. It foresees by the time
//! the card is busy, not by the frame's, so a wait never feeds on the idle
//! time it makes. Without a usable report the driver sleeps, as frames must
//! not queue.
//!
//! (Its first form steered by how early a frame's submission begins. That
//! does not grow with the distance, so the wait either ran out or gave way
//! to the driver's for good.)
//!
//! Only for Reflex through Streamline and without the layer's own frame cap,
//! whose limit the driver's sleep keeps.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The driver's sleep.
    Driver,
    /// The driver's sleep, let use the frame markers (`useMarkersToOptimize`).
    Markers,
    /// [`Ahead`], with the distance in milliseconds.
    Card(u8),
    /// No wait.
    Off,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Driver => "driver",
            Self::Markers => "markers",
            Self::Card(_) => "card",
            Self::Off => "off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    One(Mode),
    /// For tests in the title: the first `count` of `modes` in turn, each `lines` log lines long.
    Turns { modes: [Mode; TURNS], count: usize, lines: u32 },
}

const TURNS: usize = 4;
/// `cycle`.
const CYCLE: Asked =
    Asked::Turns { modes: [Mode::Driver, Mode::Card(25), Mode::Card(30), Mode::Card(35)], count: TURNS, lines: 3 };
/// Of a list of modes: about 30 seconds each.
const LIST_LINES: u32 = 6;
/// The distance of `card`, in milliseconds.
const AHEAD: u8 = 26;

/// `LARP_REFLEX_AHEAD`.
fn ahead_of(value: Option<&str>) -> u8 {
    value.and_then(|v| v.trim().parse::<u8>().ok()).filter(|ms| (15..=60).contains(ms)).unwrap_or(AHEAD)
}

fn parse(value: Option<&str>, ahead: u8) -> Option<Asked> {
    let value = value?.trim().to_ascii_lowercase();
    let one = |name: &str| match name.trim() {
        "driver" => Some(Mode::Driver),
        "markers" => Some(Mode::Markers),
        "card" => Some(Mode::Card(ahead)),
        "off" | "0" => Some(Mode::Off),
        _ => None,
    };
    if value.is_empty() {
        return None;
    }
    if value == "cycle" {
        return Some(CYCLE);
    }
    let modes: Option<Vec<Mode>> = value.split(',').map(one).collect();
    match modes.as_deref() {
        Some(&[mode]) => Some(Asked::One(mode)),
        Some(list) if list.len() <= TURNS => {
            let mut modes = [Mode::Driver; TURNS];
            modes[..list.len()].copy_from_slice(list);
            Some(Asked::Turns { modes, count: list.len(), lines: LIST_LINES })
        }
        _ => {
            tracing::warn!(
                "LARP_REFLEX_WAIT={value}: expected driver, markers, card or off, up to four of them with commas between, \
                 or cycle; not used"
            );
            None
        }
    }
}

fn asked() -> Option<Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let var = |name: &str| std::env::var(name).ok();
        let asked = parse(var("LARP_REFLEX_WAIT").as_deref(), ahead_of(var("LARP_REFLEX_AHEAD").as_deref()));
        if let Some(asked) = asked {
            tracing::info!(?asked, "Reflex: the wait before a game tick (LARP_REFLEX_WAIT)");
        }
        asked
    })
}

static TURN: AtomicU8 = AtomicU8::new(0);
static LINES: AtomicU32 = AtomicU32::new(0);

/// The mode now; `None` without `LARP_REFLEX_WAIT`: everything as without this module.
fn mode() -> Option<Mode> {
    asked().map(|asked| match asked {
        Asked::One(mode) => mode,
        Asked::Turns { modes, count, .. } => modes[TURN.load(Relaxed) as usize % count],
    })
}

/// Whether the driver's sleep may be called at all, where `LARP_REFLEX_WAIT` says so.
pub(crate) fn driver_sleeps() -> Option<bool> {
    asked().map(|asked| asked != Asked::One(Mode::Off))
}

/// What the driver reports of one finished frame, in microseconds of its clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Times {
    pub(crate) frame: u64,
    pub(crate) sim: i64,
    pub(crate) submit: i64,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) busy: i64,
    /// From the end of the frame before to the end of this one.
    pub(crate) period: i64,
}

impl Times {
    fn usable(&self) -> bool {
        self.frame != 0 && self.sim > 0 && self.submit >= self.sim && self.end > self.submit && self.start > 0
    }

    fn busy_ms(&self) -> f64 {
        (if self.busy > 0 { self.busy } else { self.end - self.start }) as f64 / 1e3
    }

    fn period_ms(&self, last: &Self) -> f64 {
        (if self.period > 0 { self.period } else { self.end - last.end }) as f64 / 1e3
    }
}

/// A frame on its way: when its tick began and when its submission did, in
/// microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sent {
    frame: u64,
    sim: i64,
    submit: Option<i64>,
}

/// The last few values.
struct Recent {
    values: VecDeque<f64>,
    most: usize,
}

impl Recent {
    fn new(most: usize) -> Self {
        Self { values: VecDeque::with_capacity(most), most }
    }

    fn push(&mut self, value: f64) {
        if self.values.len() == self.most {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    /// The value with `share` of them below it, once there are [`Self::LEAST`].
    fn at(&self, share: f64) -> Option<f64> {
        const LEAST: usize = 8;
        let mut values: Vec<f64> = self.values.iter().copied().collect();
        values.sort_unstable_by(f64::total_cmp);
        (values.len() >= LEAST).then(|| values[((values.len() as f64 * share) as usize).min(values.len() - 1)])
    }
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable_by(f64::total_cmp);
    values[values.len() / 2]
}

/// See the module's description. Milliseconds, except in [`Times`] and [`Sent`].
struct Ahead {
    /// From a tick's begin until the card is done with the frame before it.
    want: f64,
    last: Option<Times>,
    busy: Recent,
    /// From ticks to their submissions.
    lead: Recent,
    /// What the distances reported so far add to `want`.
    correction: f64,
    /// The wait before the last tick.
    before: f64,
}

impl Ahead {
    const GAIN: f64 = 0.05;
    const CORRECTS: f64 = 10.0;
    /// A wait grows by no more than this from tick to tick, so frames under way drain smoothly.
    const WAIT_GROWS: f64 = 5.0;
    const UNDER_WAY_MOST: usize = 8;
    /// A longer period is a load, a menu or a hitch.
    const HITCH: f64 = 100.0;

    fn new() -> Self {
        Self { want: f64::from(AHEAD), last: None, busy: Recent::new(8), lead: Recent::new(32), correction: 0.0, before: 0.0 }
    }

    /// Steers for another distance; what was learnt of the frames stays.
    fn aim(&mut self, want: f64) {
        if self.want != want {
            (self.want, self.correction) = (want, 0.0);
        }
    }

    /// A frame the card has finished, in the frames' order.
    fn finished(&mut self, t: &Times) {
        let Some(last) = self.last.replace(*t) else { return };
        let period = t.period_ms(&last);
        if period <= 0.0 || period > Self::HITCH {
            return;
        }
        self.busy.push(t.busy_ms());
        self.lead.push((t.submit - t.sim) as f64 / 1e3);
        if t.frame == last.frame + 1 {
            let distance = (last.end - t.sim) as f64 / 1e3;
            // (Down by up to a frame: under a frame cap the card is done later than its work says.)
            self.correction = (self.correction + Self::GAIN * (self.want - distance)).clamp(-period, Self::CORRECTS);
        }
    }

    /// The wait before a tick that could begin at `now`, with `under_way` the frames whose ticks came
    /// before it, oldest first; all in the driver's clock. `None` if it cannot be told.
    fn answer(&mut self, now: i64, under_way: &[Sent]) -> Option<f64> {
        let wait = self.wait(now, under_way);
        self.before = wait.unwrap_or(0.0);
        wait
    }

    fn wait(&self, now: i64, under_way: &[Sent]) -> Option<f64> {
        let (last, busy, lead) = (self.last?, self.busy.at(0.5)?, self.lead.at(0.25)?);
        let since = |us: i64| (us - last.end) as f64 / 1e3;
        let mut free = 0.0;
        let mut count = 0;
        for sent in under_way.iter().filter(|s| s.frame > last.frame) {
            let arrives = sent.submit.map_or_else(|| (since(sent.sim) + lead).max(since(now)), since);
            free = f64::max(free, arrives) + busy;
            count += 1;
        }
        if count >= Self::UNDER_WAY_MOST {
            return None;
        }
        let begin = free - self.want - self.correction - since(now);
        Some(begin.min(self.before + Self::WAIT_GROWS).min(busy).max(0.0))
    }
}

/// What a log line says of the frames since the last one.
#[derive(Default)]
struct Sums {
    lag: Vec<f64>,
    periods: Vec<f64>,
    busy: f64,
    idle: f64,
    lead: Vec<f64>,
    distance: Vec<f64>,
    waited: f64,
    ticks: u32,
    by_driver: u32,
    reports: u32,
    reports_us: u64,
}

struct State {
    mode: Option<Mode>,
    wait: Ahead,
    seen: Option<Times>,
    /// The driver's clock less ours.
    clock: Option<i64>,
    /// Frames whose times agree with our own marks of them, and that do not.
    agree: [u32; 2],
    said: bool,
    times: Vec<Times>,
    sums: Sums,
    ticks: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The last frames whose ticks began, in our clock.
static SENT: Mutex<VecDeque<Sent>> = Mutex::new(VecDeque::new());
const SENT_KEPT: usize = 80;
/// Without [`Mode::Card`] the report is only for the log: every so many ticks (it holds 64 frames).
const REPORT_EVERY: u32 = 16;

fn now_us() -> i64 {
    static SINCE: OnceLock<Instant> = OnceLock::new();
    SINCE.get_or_init(Instant::now).elapsed().as_micros() as i64 + 1
}

fn sent() -> std::sync::MutexGuard<'static, VecDeque<Sent>> {
    SENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The simulation of `frame` begins (update thread).
pub(crate) fn simulated(frame: u64) {
    if asked().is_none() {
        return;
    }
    let mut sent = sent();
    if sent.len() == SENT_KEPT {
        sent.pop_front();
    }
    sent.push_back(Sent { frame, sim: now_us(), submit: None });
}

/// The submission of `frame` begins (submit thread).
pub(crate) fn submitted(frame: u64) {
    if asked().is_none() {
        return;
    }
    let now = now_us();
    if let Some(s) = sent().iter_mut().rev().find(|s| s.frame == frame) {
        s.submit = Some(now);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    Driver,
    Ours(Duration),
}

/// What to do before the next tick, on the update thread; `None` without `LARP_REFLEX_WAIT`.
/// `remark` gives the driver its options again after a change of what it may use.
pub(crate) fn before_tick(remark: impl FnOnce()) -> Option<Plan> {
    let mode = mode()?;
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = state.get_or_insert_with(State::new);
    if state.mode != Some(mode) {
        state.mode = Some(mode);
        tracing::info!(?mode, frame = sent().back().map(|s| s.frame), "Reflex wait: from now on");
        if let Mode::Card(ahead) = mode {
            state.wait.aim(f64::from(ahead));
        }
        if crate::slfg::use_markers(mode == Mode::Markers) {
            remark();
        }
    }
    state.ticks = state.ticks.wrapping_add(1);
    if matches!(mode, Mode::Card(_)) || state.ticks.is_multiple_of(REPORT_EVERY) {
        state.read();
    }
    state.sums.ticks += 1;
    let wait = match mode {
        Mode::Driver | Mode::Markers => None,
        Mode::Off => Some(0.0),
        Mode::Card(_) => state.answer(),
    };
    state.sums.by_driver += u32::from(wait.is_none());
    Some(wait.map_or(Plan::Driver, |ms| Plan::Ours(Duration::from_micros((ms * 1e3) as u64))))
}

/// The wait before the tick took `us` microseconds, whoever waited.
pub(crate) fn waited(us: u64) {
    if asked().is_none() {
        return;
    }
    if let Some(state) = STATE.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        state.sums.waited += us as f64 / 1e3;
    }
}

impl State {
    fn new() -> Self {
        Self {
            mode: None,
            wait: Ahead::new(),
            seen: None,
            clock: None,
            agree: [0; 2],
            said: false,
            times: Vec::with_capacity(64),
            sums: Sums::default(),
            ticks: 0,
        }
    }

    fn read(&mut self) {
        let before = Instant::now();
        let code = crate::slfg::reflex_reports(&mut self.times);
        self.sums.reports += 1;
        self.sums.reports_us += before.elapsed().as_micros() as u64;
        let mut times = std::mem::take(&mut self.times);
        times.retain(Times::usable);
        times.sort_unstable_by_key(|t| t.frame);
        if !self.said && self.ticks > 600 {
            self.said = true;
            let ours = sent().back().map(|s| s.frame);
            tracing::info!(
                code,
                usable = times.len(),
                newest = ?times.last(),
                our_newest_tick = ours,
                agree = ?self.agree,
                "Reflex: the driver's report of the frames (LARP_REFLEX_WAIT)"
            );
        }
        let newer = self.seen.map_or(0, |t| t.frame);
        for t in times.iter().filter(|t| t.frame > newer) {
            self.take(t);
        }
        self.times = times;
    }

    fn take(&mut self, t: &Times) {
        let ours = sent().iter().find(|s| s.frame == t.frame).copied();
        let last = self.seen.replace(*t);
        if let Some(Sent { submit: Some(submit), .. }) = ours {
            let clock = t.submit - submit;
            if let Some(was) = self.clock.replace(clock) {
                // The same frame marked on both clocks: they must run alike.
                self.agree[usize::from((clock - was).abs() > 2_000)] += 1;
            }
        }
        self.wait.finished(t);
        let Some(last) = last else { return };
        let period = t.period_ms(&last);
        if period <= 0.0 || period > Ahead::HITCH {
            return;
        }
        self.sums.periods.push(period);
        self.sums.busy += t.busy_ms();
        self.sums.idle += (period - t.busy_ms()).max(0.0);
        self.sums.lag.push((t.end - t.sim) as f64 / 1e3);
        self.sums.lead.push((t.submit - t.sim) as f64 / 1e3);
        if t.frame == last.frame + 1 {
            self.sums.distance.push((last.end - t.sim) as f64 / 1e3);
        }
    }

    /// Whether the report's clock and frame numbers are the ones we mark.
    fn trusted(&self) -> bool {
        self.agree[0] > 8 && self.agree[1] * 4 < self.agree[0]
    }

    fn answer(&mut self) -> Option<f64> {
        let clock = self.clock.filter(|_| self.trusted())?;
        let mut under_way: Vec<Sent> = sent().iter().rev().take(Ahead::UNDER_WAY_MOST + 8).copied().collect();
        under_way.reverse();
        for s in &mut under_way {
            s.sim += clock;
            s.submit = s.submit.map(|us| us + clock);
        }
        self.wait.answer(now_us() + clock, &under_way)
    }
}

/// Behind the frame line (`crate::reflex::line`).
pub(crate) fn line() {
    let Some(asked) = asked() else { return };
    let turn = LINES.fetch_add(1, Relaxed);
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(state) = state.as_mut() else { return };
    let mut sums = std::mem::take(&mut state.sums);
    let frames = sums.periods.len();
    let each = |sum: f64| sum / frames.max(1) as f64;
    let lines = if let Asked::Turns { lines, .. } = asked { lines } else { 0 };
    tracing::info!(
        "  Reflex wait: mode={} want={} settled={} frames={} period={:.1} busy={:.1} idle={:.1} lag={:.1} distance={:.1} \
         lead={:.1} waited={:.1} by_driver={}/{} correction={:.1} agree={:?} report_us={:.0}",
        state.mode.map_or("none", Mode::name),
        if let Some(Mode::Card(ahead)) = state.mode { ahead } else { 0 },
        lines == 0 || turn % lines != 0,
        frames,
        median(&mut sums.periods),
        each(sums.busy),
        each(sums.idle),
        median(&mut sums.lag),
        median(&mut sums.distance),
        median(&mut sums.lead),
        sums.waited / f64::from(sums.ticks.max(1)),
        sums.by_driver,
        sums.ticks,
        state.wait.correction,
        state.agree,
        sums.reports_us as f64 / f64::from(sums.reports.max(1)),
    );
    if lines != 0 && turn % lines == lines - 1 {
        TURN.fetch_add(1, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_read_their_values() {
        let one = |mode| Some(Asked::One(mode));
        assert_eq!(parse(None, 26), None);
        assert_eq!(parse(Some(" "), 26), None);
        assert_eq!(parse(Some("fast"), 26), None);
        assert_eq!(parse(Some("0"), 26), one(Mode::Off));
        assert_eq!(parse(Some("off"), 26), one(Mode::Off));
        assert_eq!(parse(Some(" Card "), 31), one(Mode::Card(31)));
        assert_eq!(parse(Some("driver"), 26), one(Mode::Driver));
        assert_eq!(parse(Some("markers"), 26), one(Mode::Markers));
        assert_eq!(parse(Some("cycle"), 26), Some(CYCLE));
        let Some(Asked::Turns { modes, count: 2, lines: LIST_LINES }) = parse(Some("off, Driver"), 26) else { panic!() };
        assert_eq!(modes[..2], [Mode::Off, Mode::Driver]);
        for not in ["off,", "off,fast", "off,off,off,off,off", ","] {
            assert_eq!(parse(Some(not), 26), None, "{not}");
        }
        assert_eq!([None, Some(""), Some("0"), Some("200"), Some("far")].map(ahead_of), [AHEAD; 5]);
        assert_eq!(ahead_of(Some(" 35 ")), 35);
    }

    /// A small model of the title: the update, render and submit threads hold each other back as the
    /// title's do. The submit thread hands over a frame in ten pieces, each once it is recorded, and the
    /// card runs each as it comes.
    #[derive(Clone, Copy)]
    struct Game {
        update: f64,
        render: f64,
        submit: f64,
        card: f64,
        uneven: f64,
        cap: f64,
        /// Every 300 frames all of the work changes by this share.
        swing: f64,
        report: bool,
    }

    /// Fitted to the city as it ran on 2026-12-24 without a wait: there 42 ms from tick to submission, input
    /// 67 ms old, the card idle 1.0 ms; here 44, 69 and 1.1. (With the driver's sleep the title's card idles
    /// more than the model's: 4.3 ms, not 1.6.)
    const CITY: Game =
        Game { update: 6.0, render: 22.0, submit: 22.0, card: 21.0, uneven: 1.0, cap: 0.0, swing: 0.0, report: true };

    #[derive(Clone, Copy, PartialEq)]
    enum Who {
        Nobody,
        Driver,
        Ours(f64),
    }

    #[derive(Debug)]
    struct Run {
        fps: f64,
        idle: f64,
        lag: f64,
        lead: f64,
        distance: f64,
    }

    fn play(game: Game, who: Who) -> Run {
        const FRAMES: usize = 3000;
        const SKIP: usize = 300;
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut unit = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        let mut near = move |mean: f64, by: f64| {
            let normal = (0..12).map(|_| unit()).sum::<f64>() - 6.0;
            (mean + normal * by * game.uneven).max(0.3 * mean)
        };
        let us = |ms: f64| (ms * 1e3) as i64 + 1_000_000;
        // sim, submit, card's end, card's work
        let mut done: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut wait = Ahead::new();
        if let Who::Ours(want) = who {
            wait.aim(want);
        }
        let (mut free, mut told) = (0.0_f64, 0);
        let (mut rendered, mut presents) = (0.0_f64, [0.0_f64; 2]);
        let (mut time, mut idle) = (0.0, 0.0);
        let (mut lag, mut lead, mut distance) = (Vec::new(), Vec::new(), Vec::new());
        let driver = |done: &[(f64, f64, f64, f64)], now: f64| {
            let Some(k) = done.iter().rposition(|f| f.2 <= now).filter(|k| *k > 8) else { return 0.0 };
            let of = |f: fn(&(f64, f64, f64, f64)) -> f64| median(&mut done[k - 7..=k].iter().map(f).collect::<Vec<_>>());
            let ends = done[k + 1..].iter().fold(done[k].2, |end, f| end.max(f.1) + of(|f| f.3));
            (ends - of(|f| f.1 - f.0) - now).clamp(0.0, 60.0)
        };
        for n in 0..FRAMES {
            let now = free;
            while told < done.len() && done[told].2 <= now {
                let (sim, submit, end, busy) = done[told];
                let before = if told == 0 { 0.0 } else { done[told - 1].2 };
                if game.report {
                    wait.finished(&Times {
                        frame: told as u64 + 1,
                        sim: us(sim),
                        submit: us(submit),
                        start: us(end - busy),
                        end: us(end),
                        busy: (busy * 1e3) as i64,
                        period: ((end - before) * 1e3) as i64,
                    });
                }
                told += 1;
            }
            let slept = match who {
                Who::Nobody => 0.0,
                Who::Driver => driver(&done, now),
                Who::Ours(_) => {
                    let from = done.len().saturating_sub(16);
                    let under_way: Vec<Sent> = done[from..]
                        .iter()
                        .enumerate()
                        .map(|(i, f)| Sent {
                            frame: (from + i) as u64 + 1,
                            sim: us(f.0),
                            submit: (f.1 <= now).then_some(us(f.1)),
                        })
                        .collect();
                    wait.answer(us(now), &under_way).unwrap_or_else(|| driver(&done, now))
                }
            };
            let heavy = if n / 300 % 2 == 1 { 1.0 + game.swing } else { 1.0 };
            let sim = now + slept;
            let flip = (sim + near(game.update, 1.5)).max(rendered);
            free = flip + 2.0;
            let submit = (flip + 1.5).max(presents[1]);
            let records = near(game.render, 2.0) * heavy;
            rendered = (flip + records).max(presents[0]);
            let sends = near(game.submit, 2.0) * heavy;
            let busy = near(game.card, 1.2) * heavy;
            let last = done.last().map_or(0.0, |f| f.2);
            let (mut end, mut at) = (last, submit);
            for piece in 1..=10 {
                at = at.max(flip + records * f64::from(piece) / 10.0) + sends / 10.0;
                end = end.max(at) + busy / 10.0;
            }
            end = end.max(last + game.cap);
            let queued = done.len().checked_sub(2).map_or(0.0, |i| done[i].2);
            presents = [presents[1], at.max(queued)];
            if n >= SKIP {
                time += end - last;
                idle += end - last - busy;
                lag.push(end - sim);
                lead.push(submit - sim);
                distance.push(last - sim);
            }
            done.push((sim, submit, end, busy));
        }
        let frames = (FRAMES - SKIP) as f64;
        Run {
            fps: 1e3 * frames / time,
            idle: idle / frames,
            lag: median(&mut lag),
            lead: median(&mut lead),
            distance: median(&mut distance),
        }
    }

    #[test]
    fn the_model_runs_as_the_game_did() {
        let none = play(CITY, Who::Nobody);
        assert!((none.lead - 42.0).abs() < 5.0 && (none.lag - 67.0).abs() < 6.0 && (none.idle - 1.0).abs() < 0.5, "{none:?}");
        let driver = play(CITY, Who::Driver);
        assert!((driver.lead - 13.0).abs() < 4.0 && driver.lag < 48.0 && driver.idle > none.idle, "{driver:?}");
    }

    #[test]
    fn the_distance_is_the_one_asked_for() {
        let slow = Game { submit: 14.0, render: 14.0, card: 25.0, ..CITY };
        for game in [CITY, Game { swing: 0.25, uneven: 1.5, ..CITY }, slow, Game { render: 20.0, submit: 19.0, card: 20.0, cap: 21.7, ..CITY }] {
            let [none, driver] = [Who::Nobody, Who::Driver].map(|who| play(game, who));
            for want in [25.0, 30.0, 35.0] {
                let ours = play(game, Who::Ours(want));
                assert!((ours.distance - want).abs() < 3.5, "asked for {want}: {ours:?}");
                assert!(ours.fps > 0.995 * driver.fps && ours.lag < none.lag, "{ours:?}, driver {driver:?}, none {none:?}");
            }
        }
    }

    #[test]
    fn a_game_slower_than_the_card_is_hardly_slowed() {
        let slow = Game { update: 14.0, render: 30.0, submit: 20.0, card: 18.0, uneven: 2.0, ..CITY };
        for game in [Game { render: 26.0, submit: 24.0, card: 16.0, ..CITY }, slow] {
            let none = play(game, Who::Nobody);
            for want in [25.0, 30.0, 35.0] {
                let ours = play(game, Who::Ours(want));
                assert!(ours.fps > 0.985 * none.fps, "asked for {want}: {ours:?}, without a wait {none:?}");
            }
        }
    }

    #[test]
    fn without_a_report_the_driver_waits() {
        let game = Game { report: false, ..CITY };
        let [driver, ours] = [Who::Driver, Who::Ours(26.0)].map(|who| play(game, who));
        assert_eq!((driver.fps, driver.lag), (ours.fps, ours.lag));
        assert_eq!(Ahead::new().answer(5, &[]), None);
    }

    #[test]
    fn a_report_that_is_not_of_our_frames_is_not_trusted() {
        let mut state = State::new();
        assert!(!state.trusted());
        state.agree = [40, 3];
        assert!(state.trusted());
        state.agree = [40, 30];
        assert!(!state.trusted());
        state.clock = Some(0);
        assert_eq!(state.answer(), None);
    }

    #[test]
    fn unfinished_frames_are_left_out() {
        let done = Times { frame: 4, sim: 10, submit: 20, start: 25, end: 40, busy: 0, period: 30 };
        assert!(done.usable());
        assert_eq!(done.busy_ms(), 0.015);
        assert!(!Times { end: 0, ..done }.usable());
        assert!(!Times { frame: 0, ..done }.usable());
        assert!(!Times { submit: 0, ..done }.usable());
    }
}

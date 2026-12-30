//! Decides when to draw and how sharply, and measures how fast it goes.

/// Frames closer together than this are skipped, in milliseconds. It turns a 120 Hz screen into
/// 60 frames per second and leaves screens with up to 100 Hz alone.
const SHORTEST_FRAME: f64 = 9.5;

/// Skips frames on fast screens, which would only cost battery and heat.
#[derive(Debug, Default)]
pub struct FrameGate {
    last: Option<f64>,
}

impl FrameGate {
    /// Whether to draw now. Returns the milliseconds since the last drawn frame, which is 0 for
    /// the first.
    pub fn open(&mut self, now: f64) -> Option<f64> {
        let gap = self.last.map_or(0.0, |last| now - last);
        if self.last.is_some() && gap < SHORTEST_FRAME {
            return None;
        }
        self.last = Some(now);
        Some(gap)
    }
}

/// Works out how often the screen refreshes from the times at which the browser asks for frames.
#[derive(Debug)]
pub struct Refresh {
    gaps: [f64; 32],
    next: usize,
    last: Option<f64>,
}

impl Default for Refresh {
    fn default() -> Self {
        Self {
            gaps: [f64::MAX; 32],
            next: 0,
            last: None,
        }
    }
}

impl Refresh {
    pub fn tick(&mut self, now: f64) {
        if let Some(last) = self.last.replace(now) {
            self.gaps[self.next] = now - last;
            self.next = (self.next + 1) % self.gaps.len();
        }
    }

    /// Refreshes per second. Late frames only make gaps longer, so the shorter ones are right.
    pub fn rate(&self) -> f64 {
        let mut gaps = self.gaps;
        gaps.sort_by(f64::total_cmp);
        1000.0 / gaps[gaps.len() / 4]
    }
}

/// Pixels drawn per CSS pixel, along each side.
const RATIOS: [f32; 7] = [0.75, 0.9, 1.1, 1.3, 1.5, 1.75, 2.0];
const FIRST_RATIO: usize = RATIOS.len() - 1;
/// Frames looked at before each decision.
const WINDOW: u32 = 30;
/// Average milliseconds per frame above which the map is too slow, and below which it is smooth.
/// In between, nothing changes.
const SLOW: f64 = 20.0;
const SMOOTH: f64 = 17.6;
/// Smooth windows in a row before trying a sharper picture.
const PATIENCE: u32 = 8;
const MOST_PATIENCE: u32 = 128;

/// Draws fewer pixels when the graphics chip cannot keep up, and more when it can.
#[derive(Debug)]
pub struct RenderScale {
    step: usize,
    device_ratio: f32,
    frames: u32,
    total: f64,
    smooth: u32,
    patience: u32,
    /// The last change made the picture sharper, and has not proved itself yet.
    trying: bool,
    /// Step and frame time from before the picture was first made less sharp.
    descent: Option<(usize, f64)>,
    /// Windows left in which the picture must not get less sharp.
    hold: u32,
}

impl RenderScale {
    pub fn new(device_ratio: f32) -> Self {
        Self {
            step: FIRST_RATIO,
            device_ratio,
            frames: 0,
            total: 0.0,
            smooth: 0,
            patience: PATIENCE,
            trying: false,
            descent: None,
            hold: 0,
        }
    }

    pub fn set_device_ratio(&mut self, ratio: f32) {
        self.device_ratio = ratio;
    }

    /// Pixels to draw per CSS pixel. Never more than the screen has.
    pub fn ratio(&self) -> f32 {
        RATIOS[self.step].min(self.device_ratio)
    }

    /// Takes the time between two frames, in milliseconds.
    pub fn frame(&mut self, gap: f64) {
        // Longer than this, the page was hidden or busy with something else.
        if gap <= 0.0 || gap > 250.0 {
            return;
        }
        self.frames += 1;
        self.total += gap;
        if self.frames == WINDOW {
            let average = self.total / f64::from(WINDOW);
            (self.frames, self.total) = (0, 0.0);
            self.decide(average);
        }
    }

    fn decide(&mut self, average: f64) {
        self.hold = self.hold.saturating_sub(1);
        if average > SLOW {
            self.smooth = 0;
            if self.trying {
                // Too sharp after all, so wait longer before the next try.
                self.patience = (self.patience * 2).min(MOST_PATIENCE);
                self.trying = false;
            }
            if self.hold > 0 {
                return;
            }
            let (from, before) = *self.descent.get_or_insert((self.step, average));
            if self.step > 0 {
                self.step -= 1;
            } else if average > before * 0.92 {
                // Fewer pixels did not help, so something else is slow. A battery saver that
                // limits the frame rate does this too. A sharp picture then costs nothing.
                self.step = from;
                self.descent = None;
                self.hold = MOST_PATIENCE;
            }
        } else if average < SMOOTH {
            self.descent = None;
            self.smooth += 1;
            if self.smooth >= self.patience && self.can_sharpen() {
                self.step += 1;
                self.smooth = 0;
                self.trying = true;
            }
        } else {
            self.smooth = 0;
        }
    }

    fn can_sharpen(&self) -> bool {
        self.step + 1 < RATIOS.len() && RATIOS[self.step] < self.device_ratio
    }
}

/// Seconds per pass, and seconds at its start that do not count.
const PASS: f64 = 8.0;
const WARM_UP: f64 = 1.0;
/// How sharp each pass draws, compared to normal. If far fewer pixels make no difference, the
/// processor is the limit and not the graphics chip.
const PASSES: [f32; 2] = [1.0, 0.4];

/// Speed of one pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speed {
    /// Average milliseconds from one frame to the next.
    pub frame: f64,
    /// Average milliseconds of work on the main thread per frame.
    pub work: f64,
    /// Average milliseconds of the slowest 1% of frames.
    pub slowest: f64,
    pub width: u32,
    pub height: u32,
}

/// Measures speed, first at normal sharpness and then with far fewer pixels.
#[derive(Debug, Default)]
pub struct Measurement {
    results: Vec<Speed>,
    started: Option<f64>,
    gaps: Vec<f64>,
    work: f64,
}

impl Measurement {
    /// How sharp to draw now, compared to normal.
    pub fn scale(&self) -> f32 {
        PASSES[self.results.len().min(PASSES.len() - 1)]
    }

    /// Takes one frame, with all times in milliseconds. Returns the speed of every pass at the end.
    pub fn frame(
        &mut self,
        now: f64,
        gap: f64,
        work: f64,
        (width, height): (u32, u32),
    ) -> Option<&[Speed]> {
        let started = *self.started.get_or_insert(now);
        let elapsed = (now - started) / 1000.0;
        if elapsed >= WARM_UP {
            self.gaps.push(gap);
            self.work += work;
        }
        if elapsed < PASS {
            return None;
        }

        let count = self.gaps.len();
        self.gaps.sort_by(f64::total_cmp);
        let average = |gaps: &[f64]| gaps.iter().sum::<f64>() / gaps.len() as f64;
        self.results.push(Speed {
            frame: average(&self.gaps),
            work: self.work / count as f64,
            slowest: average(&self.gaps[count - count.div_ceil(100)..]),
            width,
            height,
        });
        self.gaps.clear();
        self.work = 0.0;
        self.started = None;
        (self.results.len() == PASSES.len()).then_some(&self.results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames drawn in one second on a screen with this refresh rate.
    fn frames_per_second(rate: u32) -> usize {
        let mut gate = FrameGate::default();
        (0..rate)
            .filter(|tick| {
                gate.open(f64::from(*tick) * 1000.0 / f64::from(rate))
                    .is_some()
            })
            .count()
    }

    #[test]
    fn fast_screens_are_held_back() {
        assert_eq!(frames_per_second(60), 60);
        assert_eq!(frames_per_second(90), 90);
        assert_eq!(frames_per_second(100), 100);
        assert_eq!(frames_per_second(120), 60);
    }

    #[test]
    fn late_frames_do_not_hide_the_refresh_rate() {
        let mut refresh = Refresh::default();
        let mut now = 0.0;
        for tick in 0..100 {
            now += if tick % 3 == 0 { 25.0 } else { 1000.0 / 120.0 };
            refresh.tick(now);
        }
        assert!((refresh.rate() - 120.0).abs() < 0.1);
    }

    /// Runs `windows` decisions with a frame time that depends on the pixels drawn.
    fn run(scale: &mut RenderScale, windows: u32, frame: impl Fn(f32) -> f64) {
        for _ in 0..windows * WINDOW {
            scale.frame(frame(scale.ratio()));
        }
    }

    #[test]
    fn a_slow_graphics_chip_gets_fewer_pixels() {
        let mut scale = RenderScale::new(2.6);
        run(&mut scale, 20, |ratio| f64::from(ratio * ratio) * 14.0);
        assert!(scale.ratio() < 1.3 && scale.ratio() > 0.75, "{scale:?}");
    }

    #[test]
    fn a_fast_graphics_chip_gets_more_pixels() {
        let mut scale = RenderScale::new(2.6);
        run(&mut scale, 40, |_| 16.7);
        assert_eq!(scale.ratio(), 2.0);
    }

    #[test]
    fn never_draws_more_pixels_than_the_screen_has() {
        let mut scale = RenderScale::new(1.0);
        run(&mut scale, 40, |_| 16.7);
        assert_eq!(scale.ratio(), 1.0);
    }

    #[test]
    fn a_limited_frame_rate_does_not_blur_the_picture() {
        let mut scale = RenderScale::new(2.6);
        run(&mut scale, 10, |_| 33.3);
        assert_eq!(scale.ratio(), 2.0);
    }

    #[test]
    fn a_failed_try_is_repeated_less_and_less_often() {
        let mut scale = RenderScale::new(2.6);
        let mut changes = 0;
        let mut before = scale.ratio();
        for _ in 0..200 * WINDOW {
            scale.frame(if scale.ratio() > 1.5 { 25.0 } else { 16.7 });
            changes += u32::from(scale.ratio() != before);
            before = scale.ratio();
        }
        assert!((2..=10).contains(&changes), "{changes}");
    }

    #[test]
    fn time_spent_in_the_background_is_ignored() {
        let mut scale = RenderScale::new(2.6);
        run(&mut scale, 5, |_| 5000.0);
        assert_eq!(scale.ratio(), 2.0);
    }

    #[test]
    fn a_measurement_has_two_passes_and_skips_their_start() {
        let mut measurement = Measurement::default();
        let mut now = 0.0;
        let results = loop {
            let full = measurement.scale() == 1.0;
            // The first second of each pass is slow and must not count.
            let warm = measurement.started.is_none_or(|start| now - start < 900.0);
            let gap = if warm {
                50.0
            } else if full {
                20.0
            } else {
                10.0
            };
            now += gap;
            if let Some(results) = measurement.frame(now, gap, gap / 2.0, (100, 200)) {
                break results.to_vec();
            }
        };
        assert_eq!(results.len(), 2);
        assert!((results[0].frame - 20.0).abs() < 0.2, "{results:?}");
        assert!((results[1].frame - 10.0).abs() < 0.2, "{results:?}");
        assert!((results[1].work - 5.0).abs() < 0.2, "{results:?}");
        assert!(now < 20_000.0);
    }
}

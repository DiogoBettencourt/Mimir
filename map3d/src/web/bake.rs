//! Shares out the work of generating planets.
//!
//! Workers do it, so that the map keeps moving. Until the first one is ready, and where the
//! browser allows none, the page does it in small pieces between frames.

use std::collections::VecDeque;

use js_sys::{Array, Float32Array, Uint8Array};
use shared::PlanetKind;
use wasm_bindgen::prelude::*;
use web_sys::Worker;

use super::{object, renderer::DIVISIONS};
use crate::{
    scene::Body,
    sphere::{Baked, PlanetBake},
    surface::Generator,
};

/// Width of a texture face at first, and once the planet is on screen.
const COARSE: usize = 64;
const FINE: usize = 256;
const FINE_CLOUDS: usize = 128;
/// Parts in which a fine planet arrives: the surface and the clouds.
pub const FINE_PARTS: usize = 2;

/// A finished part of a planet, in memory that workers can hand over without a copy.
pub enum Part {
    Ground(Float32Array),
    Surface {
        size: usize,
        colour: Uint8Array,
        normal: Uint8Array,
    },
    Clouds {
        size: usize,
        map: Uint8Array,
    },
}

impl From<Baked> for Part {
    fn from(baked: Baked) -> Self {
        let bytes = |data: &[u8]| Uint8Array::new_from_slice(data);
        match baked {
            Baked::Ground(corners) => {
                Self::Ground(Float32Array::new_from_slice(corners.as_flattened()))
            }
            Baked::Surface(maps) => Self::Surface {
                size: maps.colour.size,
                colour: bytes(&maps.colour.data),
                normal: bytes(&maps.normal.data),
            },
            Baked::Clouds(map) => Self::Clouds {
                size: map.size,
                map: bytes(&map.data),
            },
        }
    }
}

impl Part {
    /// The size, 0 for ground, and then the arrays.
    fn to_message(&self) -> Array {
        match self {
            Self::Ground(corners) => Array::of2(&0.into(), corners),
            Self::Surface {
                size,
                colour,
                normal,
            } => Array::of3(&(*size as u32).into(), colour, normal),
            Self::Clouds { size, map } => Array::of2(&(*size as u32).into(), map),
        }
    }

    fn from_message(message: &Array) -> Option<Self> {
        let size = message.get(0).as_f64()? as usize;
        let bytes = |index| message.get(index).dyn_into::<Uint8Array>().ok();
        Some(match (size, message.length()) {
            (0, _) => Self::Ground(message.get(1).dyn_into().ok()?),
            (_, 2) => Self::Clouds {
                size,
                map: bytes(1)?,
            },
            _ => Self::Surface {
                size,
                colour: bytes(1)?,
                normal: bytes(2)?,
            },
        })
    }
}

/// One planet to generate, coarse or fine.
#[derive(Debug, Clone, Copy)]
struct Job {
    /// Place of the planet in the list.
    planet: usize,
    kind: PlanetKind,
    seed: u32,
    fine: bool,
}

fn start(kind: PlanetKind, seed: u32, fine: bool) -> PlanetBake {
    let generator = Generator::new(kind, seed);
    if fine {
        PlanetBake::textures(generator, seed, FINE, FINE_CLOUDS)
    } else {
        PlanetBake::preview(generator, seed, DIVISIONS, COARSE)
    }
}

struct Helper {
    id: u32,
    worker: Worker,
    /// What it is working on, and the number of that work.
    job: Option<(u32, Job)>,
}

/// What came of some work.
pub struct Progress {
    pub planet: usize,
    pub part: Option<Part>,
    /// Whether it belongs to the fine planet, which replaces the coarse one.
    pub fine: bool,
    /// Whether that was the last part.
    pub done: bool,
}

#[derive(Default)]
pub struct Bakery {
    waiting: VecDeque<Job>,
    helpers: Vec<Helper>,
    /// Numbers given to helpers and their work so far.
    numbers: u32,
    /// The first waiting job, as far as the page itself has got with it.
    own: Option<PlanetBake>,
    paused: bool,
}

impl Bakery {
    /// Starts on these planets, and forgets everything that was still to do.
    pub fn start(&mut self, bodies: &[Body]) {
        // Coarse planets first, so that all of them can soon be seen.
        self.waiting = [false, true]
            .into_iter()
            .flat_map(|fine| {
                bodies.iter().enumerate().map(move |(planet, body)| Job {
                    planet,
                    kind: body.planet.kind,
                    seed: body.planet.seed,
                    fine,
                })
            })
            .collect();
        self.own = None;
        for helper in &mut self.helpers {
            helper.job = None;
        }
        self.share_out();
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() && self.helpers.iter().all(|helper| helper.job.is_none())
    }

    /// Whether the page has to do the work itself.
    pub fn is_alone(&self) -> bool {
        self.helpers.is_empty()
    }

    /// Takes on a worker that is ready for work. Returns its number.
    pub fn hire(&mut self, worker: Worker) -> u32 {
        self.numbers += 1;
        let id = self.numbers;
        self.helpers.push(Helper {
            id,
            worker,
            job: None,
        });
        self.pause(self.paused);
        self.share_out();
        id
    }

    /// Stops all work for a while, so that it does not disturb a measurement.
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        for helper in &self.helpers {
            // As in `share_out`, this cannot fail.
            let _ = helper
                .worker
                .post_message(&object([("paused", paused.into())]));
        }
    }

    /// Gives the work of a broken worker to someone else.
    pub fn dismiss(&mut self, id: u32) {
        if let Some(index) = self.helpers.iter().position(|helper| helper.id == id) {
            let helper = self.helpers.remove(index);
            helper.worker.terminate();
            if let Some((_, job)) = helper.job {
                self.own = None;
                self.waiting.push_front(job);
            }
            self.share_out();
        }
    }

    /// Takes a message from a worker: the number of the work, whether it is finished, and a part.
    /// Work that is no longer wanted gives nothing.
    pub fn receive(&mut self, id: u32, message: &Array) -> Option<Progress> {
        let helper = self.helpers.iter_mut().find(|helper| helper.id == id)?;
        let (number, job) = helper.job?;
        if message.get(0) != number {
            return None;
        }
        let done = message.get(1).is_truthy();
        if done {
            helper.job = None;
            self.share_out();
        }
        Some(Progress {
            planet: job.planet,
            part: Part::from_message(message.get(2).unchecked_ref()),
            fine: job.fine,
            done,
        })
    }

    fn share_out(&mut self) {
        for helper in &mut self.helpers {
            if helper.job.is_some() {
                continue;
            }
            let Some(job) = self.waiting.pop_front() else {
                return;
            };
            self.own = None;
            self.numbers += 1;
            let message = object([
                ("number", self.numbers.into()),
                ("kind", (job.kind as u32).into()),
                ("seed", job.seed.into()),
                ("fine", job.fine.into()),
            ]);
            // Plain numbers can always be sent.
            let _ = helper.worker.post_message(&message);
            helper.job = Some((self.numbers, job));
        }
    }

    /// Does a short piece of the waiting work on the page itself.
    pub fn step(&mut self) -> Option<Progress> {
        if self.paused {
            return None;
        }
        let job = *self.waiting.front()?;
        let bake = self
            .own
            .get_or_insert_with(|| start(job.kind, job.seed, job.fine));
        let part = bake.step().map(Part::from);
        let done = bake.is_done();
        if done {
            self.own = None;
            self.waiting.pop_front();
        }
        Some(Progress {
            planet: job.planet,
            part,
            fine: job.fine,
            done,
        })
    }
}

/// Generates one planet inside a worker. See worker.js.
#[wasm_bindgen]
pub struct WorkerBake(PlanetBake);

#[wasm_bindgen]
impl WorkerBake {
    /// `kind` is a place in [`PlanetKind::ALL`].
    #[wasm_bindgen(constructor)]
    pub fn new(kind: usize, seed: u32, fine: bool) -> Self {
        Self(start(PlanetKind::ALL[kind], seed, fine))
    }

    /// Does a short piece of work, and returns a part of the planet when that finishes one.
    pub fn step(&mut self) -> Option<Array> {
        self.0.step().map(|baked| Part::from(baked).to_message())
    }

    #[wasm_bindgen(js_name = isDone)]
    pub fn is_done(&self) -> bool {
        self.0.is_done()
    }
}

//! Where the kitten and the puppy are and what they do, in frame pixels:
//! x along the ground, y up from it.
use crate::clips::CLIPS;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Post {
    Stand,
    Run,
    Crouch,
    Bow,
    Sit,
    Lie,
    Sleep,
}

pub struct Clip {
    pub name: &'static str,
    pub n: usize,
    pub fps: f32,
    pub looped: bool,
    pub post: Post,
}

pub fn clip(name: &str) -> usize {
    CLIPS.iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no clip {name}"))
}

/// Nose to nose: how far apart two pets stand when they touch.
pub const TOUCH: f32 = 148.;
/// One cycle of the walk moves this far; the feet stay where they are put.
pub const WALK_CYCLE: f32 = 23.66;
const RUN_CYCLE: f32 = 79.4;
const WALK: f32 = 50.;
const RUN: f32 = 250.;
const EDGE: f32 = 105.;
const GRAVITY: f32 = 1300.;
pub const BALL_R: f32 = 25.;
const BALL_SLOWS: f32 = 70.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sign {
    Heart,
    Z,
    Bang,
    Note,
    Spark,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// A clip: a looped one for so many seconds, another once.
    Play(&'static str, f32),
    /// To a place, walking or running.
    Go(f32, bool),
    /// Up to the other one, this far from it.
    Near(f32, bool),
    /// After the other one until it has stopped.
    Follow(f32),
    FaceOther,
    FaceBall,
    /// A jump: how far forward and how high.
    Leap(f32, f32),
    /// A jump that comes down this far beyond the other one.
    LeapOver(f32),
    /// Wait until the other one is here too.
    Meet,
    Show(Sign),
    /// The ball falls beside the pet.
    DropBall,
    /// To the ball, and send it to the other one.
    Hit,
    TakeBall,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub sign: Sign,
    pub age: f32,
    pub side: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub turn: f32,
    /// 1 is solid; it fades away once the game is over.
    pub alpha: f32,
    pub going: bool,
}

pub struct Pet {
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    pub clip: usize,
    pub frame: usize,
    pub marks: Vec<Mark>,
    pub steps: VecDeque<Step>,
    pub in_air: bool,
    v: f32,
    pos: f32,
    post: Post,
    /// Seconds into this step; below zero it has not begun.
    t: f32,
    /// A change of posture under way: clip, backwards, posture after it.
    change: Option<(usize, bool, Post)>,
    turning: Option<(f32, bool)>,
    from: f32,
    far: f32,
    high: f32,
    hit: bool,
    waiting: bool,
    skid: bool,
    /// In the hand of the user.
    pub held: bool,
    /// Falling after it was let go: how fast.
    fall: Option<f32>,
}

impl Pet {
    fn new(x: f32, dir: f32) -> Pet {
        Pet { x, y: 0., dir, clip: clip("idle"), frame: 0, marks: vec![], steps: VecDeque::new(), in_air: false, v: 0., pos: 0., post: Post::Stand, t: -1., change: None, turning: None, from: 0., far: 0., high: 0., hit: false, waiting: false, skid: false, held: false, fall: None }
    }
    pub fn busy(&self) -> bool {
        !self.steps.is_empty() || self.held || self.fall.is_some()
    }
    pub fn asleep(&self) -> bool {
        self.post == Post::Sleep && self.change.is_none() && !self.held
    }
    fn set(&mut self, name: &str) {
        let c = clip(name);
        if c != self.clip {
            self.clip = c;
            self.pos = 0.;
        }
    }
    /// Moves the clip on; true once a clip that plays once is over.
    fn run(&mut self, dt: f32) -> bool {
        let c = &CLIPS[self.clip];
        self.pos += dt * c.fps;
        if c.looped {
            self.pos %= c.n as f32;
        }
        self.show();
        !c.looped && self.pos >= c.n as f32
    }
    fn show(&mut self) {
        self.frame = (self.pos.max(0.) as usize).min(CLIPS[self.clip].n - 1);
    }
    /// One step on the way to a posture; true when it is already there.
    fn posture(&mut self, want: Post, dt: f32) -> bool {
        let want = if want == Post::Run { Post::Stand } else { want };
        if self.change.is_none() {
            if self.post == want {
                return true;
            }
            use Post::*;
            let depth = |p: Post| match p {
                Sit => 1,
                Lie => 2,
                Sleep => 3,
                _ => 0,
            };
            let ch = match (self.post, want) {
                (Crouch, _) => ("crouchdown", true, Stand),
                (Bow, _) => ("bowdown", true, Stand),
                (Stand, Crouch) => ("crouchdown", false, Crouch),
                (Stand, Bow) => ("bowdown", false, Bow),
                (a, b) if depth(b) > depth(a) => [("sitdown", false, Sit), ("liedown", false, Lie), ("doze", false, Sleep)][depth(a)],
                (a, _) => [("sitdown", true, Stand), ("liedown", true, Sit), ("doze", true, Lie)][depth(a) - 1],
            };
            self.change = Some((clip(ch.0), ch.1, ch.2));
            self.pos = 0.;
        }
        let (c, back, after) = self.change.unwrap();
        let n = CLIPS[c].n;
        self.clip = c;
        self.pos += dt * CLIPS[c].fps;
        let f = (self.pos as usize).min(n - 1);
        self.frame = if back { n - 1 - f } else { f };
        if self.pos >= n as f32 {
            self.change = None;
            self.post = after;
            self.pos = 0.;
            return self.post == want;
        }
        false
    }
    /// Turns round with a small hop, legs bent; true when it faces that way.
    fn face(&mut self, dir: f32, dt: f32) -> bool {
        if self.turning.is_none() {
            if self.dir == dir {
                return true;
            }
            if !self.posture(Post::Stand, dt) {
                return false;
            }
            self.turning = Some((0., false));
        }
        let (mut t, mut done) = self.turning.unwrap();
        t += dt / 0.3;
        if t >= 0.5 && !done {
            self.dir = -self.dir;
            done = true;
        }
        self.clip = clip("land");
        self.frame = ((if t < 0.5 { 4. - 8. * t } else { 8. * (t - 0.5) }) as usize).min(4);
        self.y = 7. * (std::f32::consts::PI * t.min(1.)).sin();
        self.turning = Some((t, done));
        if t >= 1. {
            self.y = 0.;
            self.turning = None;
            self.clip = clip("idle");
            self.pos = 0.;
            self.v = 0.;
            return true;
        }
        false
    }
    /// Towards x; true on arrival. The legs move with the ground covered.
    fn travel(&mut self, to: f32, run: bool, stop: bool, w: f32, dt: f32) -> bool {
        let to = to.clamp(EDGE, w - EDGE);
        let d = to - self.x;
        if self.turning.is_some() {
            self.face(self.dir, dt);
            return false;
        }
        if self.v < 1. && d.abs() < 2. || self.skid {
            if !self.skid {
                self.v = 0.;
                return true;
            }
            self.set("land");
            if self.run(dt) {
                self.skid = false;
                self.v = 0.;
                self.pos = 0.;
                return true;
            }
            return false;
        }
        if d.signum() != self.dir {
            self.face(d.signum(), dt);
            return false;
        }
        if !self.posture(Post::Stand, dt) {
            return false;
        }
        // a long way is not walked
        let fast = run || d.abs() > 450. || self.v > 60. && d.abs() > 200.;
        let (top, acc) = if fast { (RUN, 620.) } else { (WALK, 160.) };
        let brake = if stop { (2. * acc * 0.9 * d.abs()).sqrt().max(14.) } else { top };
        let goal = top.min(brake);
        self.v += (goal - self.v).clamp(-acc * 1.3 * dt, acc * dt);
        let go = (self.v * dt).min(d.abs());
        self.x += go * self.dir;
        let (name, cycle) = if self.v > 85. { ("run", RUN_CYCLE) } else { ("walk", WALK_CYCLE) };
        self.set(name);
        let n = CLIPS[self.clip].n as f32;
        self.pos = (self.pos + go / cycle * n) % n;
        self.show();
        if (to - self.x).abs() < 0.5 && stop {
            self.skid = run;
            self.v = 0.;
            self.pos = 0.;
            return !run;
        }
        false
    }
    fn mark(&mut self, sign: Sign) {
        let side = if self.marks.len() % 2 == 0 { 1. } else { -1. };
        self.marks.push(Mark { sign, age: 0., side });
    }
}

pub struct World {
    pub w: f32,
    /// The kitten, then the puppy.
    pub pets: [Pet; 2],
    pub ball: Option<Ball>,
    /// Which one is drawn in front.
    pub front: usize,
    pub playing: &'static str,
    rng: u64,
    last: usize,
}

pub const GAMES: &[&str] = &["greet", "chase", "ball", "wrestle", "highfive", "sneak", "nap", "potter"];

impl World {
    pub fn new(w: f32, seed: u64) -> World {
        World { w, pets: [Pet::new(w * 0.3, 1.), Pet::new(w * 0.7, -1.)], ball: None, front: 0, playing: "", rng: seed | 1, last: 99 }
    }
    pub fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn idle(&self) -> bool {
        !self.pets[0].busy() && !self.pets[1].busy()
    }
    fn say(&mut self, i: usize, s: &[Step]) {
        self.pets[i].steps.extend(s);
    }
    /// Ends what they are doing; a jump comes down first.
    fn stop(&mut self) {
        for p in &mut self.pets {
            let air = if p.in_air && !p.held { p.steps.front().copied() } else { None };
            p.steps.clear();
            p.waiting = false;
            match air {
                Some(s) => p.steps.push_back(s),
                None => p.t = -1.,
            }
        }
        if let Some(b) = &mut self.ball {
            b.going = true;
        }
    }
    /// Another width of the ground.
    pub fn widen(&mut self, w: f32) {
        self.w = w.max(4. * EDGE);
        self.stop();
        for p in &mut self.pets {
            p.x = p.x.clamp(EDGE, self.w - EDGE);
            p.from = p.from.clamp(EDGE, self.w - EDGE);
            p.far = (p.from + p.far).clamp(EDGE, self.w - EDGE) - p.from;
        }
    }
    /// A game the user asked for.
    pub fn ask(&mut self, game: &'static str) {
        if self.pets.iter().any(|p| p.held) {
            return;
        }
        self.stop();
        let a = (self.random() * 2.) as usize % 2;
        self.play(game, a);
    }
    pub fn grab(&mut self, i: usize) {
        self.stop();
        let p = &mut self.pets[i];
        p.steps.clear();
        p.t = -1.;
        p.held = true;
        p.in_air = false;
        p.fall = None;
        p.change = None;
        p.turning = None;
        p.skid = false;
        p.v = 0.;
        p.post = Post::Stand;
        self.front = i;
        self.say(1 - i, &[Step::FaceOther, Step::Play("look", 6.)]);
    }
    pub fn carry(&mut self, i: usize, x: f32, y: f32) {
        if self.pets[i].held {
            self.pets[i].x = x.clamp(EDGE, self.w - EDGE);
            self.pets[i].y = y.max(0.);
        }
    }
    pub fn let_go(&mut self, i: usize) {
        let p = &mut self.pets[i];
        if p.held {
            p.held = false;
            p.fall = Some(0.);
            p.pos = 0.;
        }
    }
    /// Petted.
    pub fn stroke(&mut self, i: usize) {
        if self.pets[i].held || self.pets[i].fall.is_some() || self.pets[i].in_air {
            return;
        }
        self.stop();
        let low = matches!(self.pets[i].post, Post::Sit | Post::Lie | Post::Sleep);
        let c = if low { "sithappy" } else { "happy" };
        self.say(i, &[Step::Show(Sign::Heart), Step::Play(c, 1.), Step::Show(Sign::Heart), Step::Play(c, 1.2)]);
    }
    /// Starts a game. `a` leads it.
    pub fn play(&mut self, game: &'static str, a: usize) {
        use Sign::*;
        use Step::*;
        let b = 1 - a;
        self.playing = game;
        let w = self.w;
        // The end of the ground further from the other one.
        let left = self.pets[a].x < self.pets[b].x;
        // games keep to a stretch of the screen: a wide one takes minutes to cross
        let (l, r) = ((self.pets[b].x - 1400.).max(EDGE + 20.), (self.pets[b].x + 1400.).min(w - EDGE - 20.));
        let (home, away) = if left { (l, r) } else { (r, l) };
        match game {
            "greet" => {
                for i in [a, b] {
                    self.say(i, &[Near(TOUCH - 4., false), FaceOther, Meet, Play("nuzzle", 1.7), Show(Heart), Play("nuzzle", 1.7), Meet, Play("happy", 1.5)]);
                }
            }
            "chase" => {
                self.say(b, &[FaceOther, Meet, Play("look", 1.1), Meet, Show(Bang)]);
                self.say(a, &[Near(260., false), FaceOther, Meet, Play("bow", 2.1), Meet]);
                self.say(a, &[Go(home, true), FaceOther, Play("crouch", 0.1), LeapOver(150.), Go(away, true), FaceOther, Meet]);
                self.say(b, &[Follow(210.), Meet]);
                self.say(a, &[Play("bow", 1.1), Play("happy", 1.5)]);
                self.say(b, &[FaceOther, Play("happy", 2.4)]);
            }
            "ball" => {
                let half = 215f32.min(w / 2. - EDGE);
                let m = ((self.pets[0].x + self.pets[1].x) / 2.).clamp(EDGE + half, w - EDGE - half);
                let s = if left { 1. } else { -1. };
                self.say(a, &[Go(m - half * s, false), FaceOther, Meet, DropBall, Play("look", 1.2), Meet]);
                self.say(b, &[Go(m + half * s, false), FaceOther, Meet, Show(Bang), Play("crouch", 1.2), Meet]);
                for _ in 0..3 {
                    self.say(a, &[Hit, Meet, Meet]);
                    self.say(b, &[Meet, Hit, Meet]);
                }
                self.say(a, &[TakeBall, FaceOther, Meet, Play("happy", 1.6)]);
                self.say(b, &[FaceOther, Meet, Show(Note), Play("bow", 1.4)]);
            }
            "wrestle" => {
                self.say(a, &[Near(270., false), FaceOther, Meet, Play("crouch", 1.3), Leap(270. - TOUCH - 6., 62.), Meet, Play("swat", 0.), Meet, Play("boop", 0.), Leap(-55., 34.), Meet, Play("bow", 1.)]);
                self.say(b, &[FaceOther, Meet, Play("bow", 1.3), Meet, Play("boop", 0.), Meet, Play("swat", 0.), Play("happy", 0.5), Meet, Play("crouch", 0.7)]);
                self.say(b, &[Leap(49., 46.), Meet, Play("swat", 0.), Play("swat", 0.), Meet]);
                self.say(a, &[Meet, Play("swat", 0.), Play("boop", 0.), Meet]);
                for i in [a, b] {
                    self.say(i, &[Near(TOUCH - 4., false), Meet, Show(Heart), Play("nuzzle", 1.8)]);
                }
            }
            "highfive" => {
                for i in [a, b] {
                    self.say(i, &[Near(TOUCH + 4., false), FaceOther, Meet, Play("sit", 1.), Meet, Play("paw", 0.), Show(Spark), Play("sithappy", 1.6), Meet]);
                }
            }
            "sneak" => {
                self.say(b, &[Play("lie", 1.), Show(Z), Play("sleep", 2.), Meet, Show(Z), Play("sleep", 1.), Meet, Show(Bang), Play("sit", 0.4), Play("look", 0.8), FaceOther, Meet]);
                self.say(a, &[Near(330., false), FaceOther, Play("crouch", 1.), Meet, Near(TOUCH - 2., false), FaceOther, Play("boop", 0.), Meet, Leap(-60., 36.), Play("bow", 1.1), Meet]);
                self.say(b, &[Near(TOUCH - 4., false), Show(Heart), Play("nuzzle", 1.8)]);
                self.say(a, &[Play("happy", 2.6)]);
            }
            "nap" => {
                let long = 9. + 14. * self.random();
                for i in [a, b] {
                    self.say(i, &[Near(TOUCH - 6., false), FaceOther, Meet, Play("sit", 0.8), Play("yawn", 0.), Play("lie", 1.6), Meet]);
                    let mut t = 0.;
                    while t < long {
                        self.say(i, &[Show(Z), Play("sleep", 3.2)]);
                        t += 3.2;
                    }
                    self.say(i, &[Meet, Play("lie", 1.), Play("yawn", 0.), Play("stretch", 0.)]);
                }
            }
            _ => {
                // each on its own side, so that neither walks through the other
                let mid = ((self.pets[0].x + self.pets[1].x) / 2.).clamp(EDGE + 100., w - EDGE - 100.);
                for i in [a, b] {
                    let (lo, hi) = if self.pets[i].x < self.pets[1 - i].x { (EDGE, mid - 80.) } else { (mid + 80., w - EDGE) };
                    let to = lo + (hi - lo) * self.random();
                    let what: &[Step] = match (self.random() * 5.) as usize {
                        0 => &[Play("sit", 4.), Play("sitlook", 2.)],
                        1 => &[Play("sit", 2.), Play("yawn", 0.), Play("stretch", 0.)],
                        2 => &[Play("lie", 5.)],
                        3 => &[Go(to, false), Play("look", 2.), Play("idle", 2.)],
                        _ => &[Play("look", 2.), Go(to, false), Play("sit", 3.)],
                    };
                    self.say(i, what);
                }
            }
        }
    }
    /// The next game by itself: quiet spells between lively ones.
    pub fn choose(&mut self) {
        let mut k = (self.random() * 11.) as usize;
        if k >= GAMES.len() {
            k = GAMES.len() - 1;
        }
        if k == self.last && k < GAMES.len() - 1 {
            k = (k + 1) % GAMES.len();
        }
        self.last = k;
        let a = (self.random() * 2.) as usize % 2;
        self.play(GAMES[k], a);
    }
    pub fn tick(&mut self, dt: f32) {
        self.roll(dt);
        for i in 0..2 {
            self.step(i, dt);
        }
        if self.pets[0].waiting && self.pets[1].waiting {
            for p in &mut self.pets {
                p.waiting = false;
                p.steps.pop_front();
                p.t = -1.;
            }
        }
        for p in &mut self.pets {
            for m in &mut p.marks {
                m.age += dt;
            }
            p.marks.retain(|m| m.age < 1.8);
        }
    }
    fn step(&mut self, i: usize, dt: f32) {
        let w = self.w;
        let ox = self.pets[1 - i].x;
        let still = self.pets[1 - i].waiting;
        let p = &mut self.pets[i];
        if p.held {
            p.set("held");
            p.run(dt);
            return;
        }
        if let Some(v) = p.fall {
            if p.y > 0. {
                p.fall = Some(v - GRAVITY * dt);
                // not faster than it can be seen
                p.y = (p.y + (v - GRAVITY * dt).max(-780.) * dt).max(0.);
                p.clip = clip("air");
                p.frame = if p.y > 60. { 4 } else { 7 };
                p.pos = 0.;
            } else {
                p.set("land");
                if p.run(dt) {
                    p.fall = None;
                }
            }
            return;
        }
        let Some(&s) = self.pets[i].steps.front() else {
            return self.rest(i, dt);
        };
        let p = &mut self.pets[i];
        let fresh = p.t < 0.;
        if fresh {
            p.t = 0.;
            p.hit = false;
        }
        let to_other = if ox >= p.x { 1. } else { -1. };
        let mut done = false;
        match s {
            Step::Play(name, secs) => {
                let c = clip(name);
                if p.turning.is_some() {
                    p.face(p.dir, dt);
                } else if p.change.is_some() || p.post != CLIPS[c].post {
                    p.posture(CLIPS[c].post, dt);
                } else {
                    if p.t == 0. {
                        p.clip = c;
                        p.pos = if p.clip == c && CLIPS[c].looped && !fresh { p.pos } else { 0. };
                    }
                    p.t += dt;
                    done = p.run(dt) || CLIPS[c].looped && p.t >= secs;
                }
            }
            Step::Go(x, run) => done = p.travel(x, run, true, w, dt),
            Step::Near(gap, run) => {
                let d = (ox - p.x).abs();
                if p.skid || p.turning.is_some() {
                    p.travel(p.x, run, true, w, dt);
                } else if d > gap + 3. {
                    p.travel(ox - to_other * gap, run, true, w, dt);
                } else if d < gap - 4. && p.x > EDGE + 1. && p.x < w - EDGE - 1. {
                    // too close: a few steps back, still looking at the other
                    if p.face(to_other, dt) && p.posture(Post::Stand, dt) {
                        p.set("walk");
                        let go = 34. * dt;
                        p.x -= p.dir * go;
                        p.pos = (p.pos - go / WALK_CYCLE * 16.).rem_euclid(16.);
                        p.show();
                    }
                } else {
                    p.v = 0.;
                    done = p.face(to_other, dt);
                }
            }
            Step::Follow(gap) => {
                if still {
                    let near = (ox - p.x).abs() < gap;
                    done = if near || p.skid { p.v = 0.; p.skid = false; true } else { p.travel(ox - to_other * (gap - 20.), true, true, w, dt) };
                } else if (ox - p.x).abs() > gap || p.turning.is_some() || p.v > 40. && (ox - p.x).abs() > gap * 0.7 {
                    p.skid = false;
                    p.travel(ox - to_other * gap * 0.6, true, false, w, dt);
                } else {
                    p.v = 0.;
                    if p.face(to_other, dt) {
                        // ducks while the other one jumps over
                        if p.posture(Post::Crouch, dt) {
                            p.set("crouch");
                            p.run(dt);
                        }
                    }
                }
            }
            Step::FaceOther => done = p.face(to_other, dt) && p.posture(Post::Stand, dt),
            Step::FaceBall => {
                let bx = self.ball.map_or(ox, |b| b.x);
                done = p.face(if bx >= p.x { 1. } else { -1. }, dt);
            }
            Step::Leap(..) | Step::LeapOver(_) => {
                if p.change.is_some() || !matches!(p.post, Post::Stand | Post::Crouch) || p.turning.is_some() {
                    p.posture(Post::Crouch, dt);
                } else if p.t == 0. && matches!(s, Step::LeapOver(_)) && (ox - p.x).abs() > 260. {
                    // waits for the other one to come close
                    if p.posture(Post::Crouch, dt) {
                        p.set("crouch");
                        p.run(dt);
                    }
                } else {
                    if p.t == 0. {
                        let (far, high) = match s {
                            Step::Leap(f, h) => (f * p.dir, h),
                            Step::LeapOver(f) => (ox + to_other * f - p.x, 205.),
                            _ => (0., 0.),
                        };
                        p.from = p.x;
                        p.far = (p.x + far).clamp(EDGE, w - EDGE) - p.x;
                        p.high = high;
                        p.post = Post::Stand;
                        p.in_air = true;
                        self.front = i;
                    }
                    p.t += dt;
                    let long = 2. * (2. * p.high / GRAVITY).sqrt();
                    let u = p.t / long;
                    if u < 1. {
                        p.x = p.from + p.far * u;
                        p.y = 4. * p.high * u * (1. - u);
                        p.clip = clip("air");
                        // a hop back stays level
                        p.frame = if p.far * p.dir < 0. { 3 } else { ((u * 9.) as usize).min(8) };
                        p.pos = 0.;
                    } else {
                        if p.in_air {
                            p.in_air = false;
                            p.x = p.from + p.far;
                            p.y = 0.;
                            p.clip = clip("land");
                            p.pos = 0.;
                        }
                        done = p.run(dt);
                    }
                }
            }
            Step::Meet => {
                p.waiting = true;
                return self.rest(i, dt);
            }
            Step::Show(m) => {
                p.mark(m);
                p.steps.pop_front();
                p.t = -1.;
                return self.step(i, dt);
            }
            Step::DropBall => {
                let x = p.x + p.dir * 105.;
                self.ball = Some(Ball { x, y: 260., vx: 0., vy: 0., turn: 0., alpha: 1., going: false });
                p.steps.pop_front();
                p.t = -1.;
                return self.step(i, dt);
            }
            Step::TakeBall => {
                if let Some(b) = &mut self.ball {
                    b.going = true;
                }
                done = true;
            }
            Step::Hit => match &mut self.ball {
                None => done = true,
                Some(b) => {
                    let side = if b.x >= p.x { 1. } else { -1. };
                    let d = (b.x - p.x).abs();
                    if p.t > 0. {
                        p.t += dt;
                        let over = p.run(dt);
                        if p.pos >= 4. && !p.hit {
                            p.hit = true;
                            // hard enough to reach the other one and no more
                            let room = ((ox - b.x).abs() - 85.).max(40.);
                            b.vx = (2. * BALL_SLOWS * room).sqrt() * (ox - b.x).signum();
                            b.vy = 150.;
                        }
                        done = over;
                    } else if p.turning.is_some() || p.dir != side {
                        p.face(side, dt);
                    } else if b.vx * side < -6. && d > 95. {
                        // it is coming: ready for it
                        p.v = 0.;
                        if p.posture(Post::Crouch, dt) {
                            p.set("crouch");
                            p.run(dt);
                        }
                    } else if d > 95. {
                        p.travel(b.x - side * 84., d > 260., true, w, dt);
                    } else if p.posture(Post::Stand, dt) {
                        p.skid = false;
                        p.v = 0.;
                        p.clip = clip("swat");
                        p.pos = 0.;
                        p.t = dt;
                        p.show();
                    }
                }
            },
        }
        if done {
            let p = &mut self.pets[i];
            p.steps.pop_front();
            p.t = -1.;
        }
    }
    /// Nothing to do: the quiet clip of the posture it is in.
    fn rest(&mut self, i: usize, dt: f32) {
        let p = &mut self.pets[i];
        p.v = 0.;
        p.skid = false;
        if p.turning.is_some() {
            p.face(p.dir, dt);
            return;
        }
        if let Some((_, _, to)) = p.change {
            p.posture(to, dt);
            return;
        }
        let name = match p.post {
            Post::Sit => "sit",
            Post::Lie => "lie",
            Post::Sleep => "sleep",
            Post::Crouch => "crouch",
            Post::Bow => "bow",
            _ => "idle",
        };
        p.set(name);
        p.run(dt);
    }
    fn roll(&mut self, dt: f32) {
        let w = self.w;
        let Some(b) = &mut self.ball else { return };
        b.x += b.vx * dt;
        b.vy -= GRAVITY * 0.8 * dt;
        b.y += b.vy * dt;
        if b.y <= 0. {
            b.y = 0.;
            b.vy = if b.vy < -70. { -b.vy * 0.52 } else { 0. };
            let slow = BALL_SLOWS * dt;
            b.vx -= b.vx.clamp(-slow, slow);
        }
        if b.x < BALL_R || b.x > w - BALL_R {
            b.x = b.x.clamp(BALL_R, w - BALL_R);
            b.vx *= -0.7;
        }
        // it does not lie inside a pet
        b.turn += b.vx * dt / BALL_R;
        if b.going {
            b.alpha -= dt / 0.7;
            if b.alpha <= 0. {
                self.ball = None;
            }
        }
    }
}

use cat_dog_pets::{clips::CLIPS, world::*};

const DT: f32 = 1. / 60.;

/// Plays for a while and looks at every step of both pets.
fn watch(w: f32, seed: u64, minutes: u32) {
    let mut a = World::new(w, seed);
    let (mut since, mut old) = (0u32, [(a.pets[0].x, 0f32, a.pets[0].dir), (a.pets[1].x, 0., a.pets[1].dir)]);
    for t in 0..minutes * 3600 {
        if a.idle() {
            a.choose();
            since = t;
        }
        assert!(t - since < 100 * 60, "stuck in {} (width {w}, seed {seed}): {:?} / {:?}", a.playing, a.pets[0].steps.front(), a.pets[1].steps.front());
        a.tick(DT);
        for (i, p) in a.pets.iter().enumerate() {
            let (x, y, d) = old[i];
            let at = format!("{} pet {i} width {w} seed {seed} clip {}", a.playing, CLIPS[p.clip].name);
            assert!(p.x > 95. && p.x < w - 95., "off the screen: {at}");
            assert!(p.y >= 0., "under the ground: {at}");
            assert!((p.x - x).abs() < 9., "jumped {} sideways: {at}", p.x - x);
            assert!((p.y - y).abs() < 14., "jumped {} upwards: {at}", p.y - y);
            assert!(p.frame < CLIPS[p.clip].n);
            // the feet slide if it moves in a clip that has no steps
            if (p.x - x).abs() > 0.05 && !p.in_air && p.y == 0. && y == 0. {
                assert!(["walk", "run"].contains(&CLIPS[p.clip].name), "slides: {at}");
            }
            if p.dir != d {
                assert_eq!(CLIPS[p.clip].name, "land", "turned without a hop: {at}");
            }
            old[i] = (p.x, p.y, p.dir);
        }
    }
}

#[test]
fn natural_on_a_wide_screen() {
    for s in 1..12 {
        watch(1900., s * 77, 30);
    }
}
#[test]
fn natural_on_a_small_screen() {
    for s in 1..12 {
        watch(900., s * 91, 30);
    }
}
#[test]
fn natural_on_a_very_wide_screen() {
    for s in 1..8 {
        watch(4200., s * 13, 30);
    }
}
/// Full HD and 4K at 100 %, at the size they have.
#[test]
fn natural_on_full_hd() {
    for s in 1..12 {
        watch(1920. / 0.315, s * 17, 30);
    }
}
#[test]
fn natural_on_4k() {
    for s in 1..8 {
        watch(3840. / 0.315, s * 19, 30);
    }
}
#[test]
fn paws_meet_in_a_high_five() {
    let mut a = World::new(1200., 5);
    a.play("highfive", 0);
    let mut met = false;
    while !a.idle() {
        a.tick(DT);
        if a.pets.iter().all(|p| CLIPS[p.clip].name == "paw") {
            met = true;
            let d = (a.pets[0].x - a.pets[1].x).abs();
            assert!((d - TOUCH).abs() < 8., "{d}");
            assert_eq!(a.pets[0].frame, a.pets[1].frame);
        }
    }
    assert!(met);
}

/// The user picks them up, drops, pets and orders them about at any moment.
#[test]
fn whole_whatever_the_user_does() {
    for seed in 1..40 {
        let w = 900. + 60. * seed as f32;
        let mut a = World::new(w, seed * 31);
        let mut r = World::new(900., seed * 7 + 1);
        let mut since = 0;
        let mut old: Vec<_> = a.pets.iter().map(|p| (p.x, p.y)).collect();
        for t in 0..20 * 3600 {
            let mut touched = false;
            let i = (r.random() * 2.) as usize % 2;
            match (r.random() * 1500.) as u32 {
                0 => a.stroke(i),
                1 => a.ask(GAMES[(r.random() * 7.) as usize]),
                2 | 3 => {
                    a.grab(i);
                    for _ in 0..40 {
                        a.carry(i, a.pets[i].x + 9., a.pets[i].y + 9.);
                        a.tick(DT);
                    }
                    a.let_go(i);
                    touched = true;
                }
                4 => {
                    a.widen(w - 100. * r.random());
                    touched = true;
                }
                _ => {}
            }
            if a.idle() {
                a.choose();
                since = t;
            }
            a.tick(DT);
            if a.pets.iter().any(|p| p.clip == clip("held")) || touched {
                since = t;
            }
            for (i, p) in a.pets.iter().enumerate() {
                let at = format!("{} pet {i} seed {seed} clip {}", a.playing, CLIPS[p.clip].name);
                assert!(p.x > 95. && p.x < a.w - 95. && p.y >= 0., "{at}");
                assert!(p.frame < CLIPS[p.clip].n);
                if !touched {
                    assert!((p.x - old[i].0).abs() < 9. && (p.y - old[i].1).abs() < 14., "jumped: {at}");
                }
                old[i] = (p.x, p.y);
            }
            assert!(t - since < 200 * 60, "stuck: {}", a.playing);
        }
    }
}

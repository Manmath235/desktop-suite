//! Prints what is on the screen, 30 times a second, for art/film.py.
use cat_dog_pets::{clips::CLIPS, world::*};
fn main() {
    let w = 900.;
    let mut a = World::new(w, 7);
    let games: Vec<String> = std::env::args().skip(1).collect();
    let mut t = 0u32;
    let mut lead = 0;
    for g in &games {
        a.play(GAMES.iter().find(|x| *x == g).unwrap(), lead);
        lead = 1 - lead;
        let start = t;
        while !a.idle() {
            a.tick(1. / 60.);
            t += 1;
            assert!(t - start < 60 * 60, "{g} never ends");
            if t % 2 == 0 {
                print!("{} {}", a.playing, a.front);
                for p in &a.pets {
                    let m: Vec<String> = p.marks.iter().map(|m| format!("{:?}:{:.2}:{}", m.sign, m.age, m.side)).collect();
                    print!(" {:.2} {:.2} {} {} {} [{}]", p.x, p.y, p.dir, CLIPS[p.clip].name, p.frame, m.join(","));
                }
                match a.ball {
                    Some(b) => println!(" {:.2} {:.2} {:.3} {:.2}", b.x, b.y, b.turn, b.alpha),
                    None => println!(" -"),
                }
            }
        }
        eprintln!("{g}: {:.1} s", (t - start) as f32 / 60.);
    }
}

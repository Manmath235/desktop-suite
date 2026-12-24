# Cat and dog desktop pets (work in progress)

A grey tabby kitten and a brown corgi puppy that live on the desktop together.

## Decided with the project owner
- Style: the pixel art in `art/reference.png`, used directly and animated.
- Colours: grey cat, brown dog, so they are easy to tell apart.
- Both pets together in one app with one installer, set up like Santa Pet
  (own app, desktop shortcut, optional start at sign in).
- They play with each other.
- Movement must be natural. Nothing may break: no gap between leg and body.

## Done
- `art/`: the rig and the animation frames, 385 per pet.
  Every frame is checked for loose pieces and holes (`check.py`).

      pip install numpy opencv-python
      cd pets/art && python3 anim.py cat && python3 anim.py dog

  This writes `cat.npz`, `dog.npz` (frames, 224x224 BGRA, foot at 110,204),
  the clip lists as JSON, and an overview sheet of each.

- `src/world.rs`: how they move and the games they play together. No Windows
  code, so `cargo test --release` checks it anywhere: never stuck, never off
  the screen, no sliding feet.
- A film of the games, made from that same code:

      cargo run --release --example record greet chase ball > rec.txt
      python3 art/film.py rec.txt preview.mp4

- `src/win.rs`: the Windows app. Click a pet to pet it, drag to pick it up,
  right-click for games, start at sign in and Quit.
- `installer/`: the installer, and `try.ps1`, which installs and uses the pets
  on a real Windows machine (`.github/workflows/pets.yml`).

Build on Linux (needs `gcc-mingw-w64-x86-64` and `nsis`):

    rustup target add x86_64-pc-windows-gnu
    cargo build --release --target x86_64-pc-windows-gnu
    cd installer && makensis -DEXE=<full path of CatDogPets.exe> -DOUT=<full path of Surprise.exe> setup.nsi

## Notes
- What people see is named "Surprise" (since 0.1.3); the files and registry keys keep `CatDogPets`, so it installs over older versions.
- Walk: one cycle moves 23.7 px (frame pixels) so the feet do not slide.
- Run: a trot, all four legs swinging, 79.4 px a cycle for the same reason.
- One size only, 31.5 % of the frames: 30 % below the first version's Small.
- Santa and the fox are not in this repository, only on the owner's PC.

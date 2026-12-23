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
- `art/`: the rig and the animation frames, 378 per pet.
  Every frame is checked for loose pieces and holes (`check.py`).

      pip install numpy opencv-python
      cd pets/art && python3 anim.py cat && python3 anim.py dog

  This writes `cat.npz`, `dog.npz` (frames, 224x224 BGRA, foot at 110,204),
  the clip lists as JSON, and an overview sheet of each.

## Not done yet
1. Animated preview of the two playing, for approval.
2. The Windows app. Plan: a separate crate here, so it does not touch
   `src/pet`. Behaviour in a plain module that can be tested anywhere;
   one small see-through window each for cat, dog and ball.
3. Play: chase, ball, play bow and paw swats, leaping over each other,
   nuzzling, high five, napping side by side.
4. Installer, built by a GitHub workflow, and a test on a real PC.

## Notes
- Walk: one cycle moves 23.7 px (frame pixels) so the feet do not slide.
- Santa and the fox are not in this repository, only on the owner's PC.

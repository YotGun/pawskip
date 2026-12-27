# Pawskip

A small Rust desktop companion for macOS and Windows 11. A pet chases your pointer, turns to show every side, plays with it, reacts to what you do and naps. The default pet is a fluffy gray brown tabby with a forehead M, white bib and socks, a ringed plume tail and a red bunny ear bowtie bell collar.

The look and movement of the pet follow the [reference reel](https://www.instagram.com/reel/DhYVuNIBjny/), with reactions modeled on [Cat cursor](https://cat-cursor-xi.vercel.app/) and its [video](https://x.com/bitan_builds/status/2136065279038029899). The collar is modeled on the [PetSoKoo bowtie collar](https://www.amazon.ca/dp/B07J1ZHYVK). All artwork and code here are original.

## Start

Get the latest build from the [releases page](../../releases/latest). Nothing needs to be installed.

- **Windows 11 x64**. Extract `Pawskip-Windows-x64.zip` and start Pawskip.exe. The build is unsigned, so Windows may warn on the first start. Choose **More info** and then **Run anyway**.
- **macOS 12 or later on Apple silicon**. Extract `Pawskip-macOS-arm64.zip` and open Pawskip. The app is not notarized, so allow it once under **System Settings, Privacy & Security, Open Anyway**.

<img src="docs/Settings.png" width="360" alt="The Pawskip panel with a playground, four pets, hats, cursors and settings">

The [motion study](docs/Chase.mp4) shows the pet in action. Both are drawn by the shipping code.

## What the pet does

| You | The pet |
| --- | --- |
| Move the pointer | Walks or gallops after it, facing the way it runs |
| Move the pointer quickly | Falls behind, runs to catch up and digs in its heels, or keeps up with **Follow** |
| Click left, right or the middle | Slaps the toy with one paw, the other paw or both, and the toy squashes |
| Hold the button | Keeps its paw on the toy |
| Drag a file, a window or anything else | Leans in with both paws and pushes it along |
| Scroll | Rolls up into a ball and turns with the page |
| Change the volume | Meows |
| Shake gently, or stroke the pet | Purrs with little hearts |
| Shake hard | Spins, drops on its back with spiral eyes and stars, and gets up dizzy |
| Wait for a busy computer | Sits down with a spinner, where the system shows a busy pointer |
| Go to another display | Runs in from the edge you crossed |
| Stop for one second | Plays a little first, then sits, washes or scratches, yawns and slowly lies down to nap |
| Move again | Wakes with a small hop |

The little games take turns. The pet rolls the toy away with its paws, wiggles and pounces on it, or has a long stretch. The toy always rolls back to the click point.

The toys move as well. The yarn rolls, the mouse runs, the fish swims, the feather rocks as it falls and the ball stretches with speed. Mouse, fish and feather point the way they go. Everything moves at the refresh rate of the display.

## Controls

- Pick Tabby, Ginger, Tuxedo or Bunny. The playground at the top runs the real pet, so move and click inside it to play. Left alone for half a minute, it naps to save power.
- Pick **None** or one of seven hats. The first three are the brown bunny hood, strawberry bonnet and blue bow. Frog, sprout, crown and party hat are extras.
- **Bell collar** is separate from hats and starts on.
- Pick the ball, yarn, mouse, fish or feather as the pointer, or **System** for the usual arrow with a pet that still follows. The center of each toy is the click point.
- Drag the slider to change the pet size from 44 to 140 pixels.
- **Movement** has two ways to go after the pointer. **Chase** is the default, where the pet runs at its own speed and has to catch up. **Follow** always keeps up.
- **Start at login** (**Start with Windows**) brings the pet out by itself. Pawskip asks about it once, on the first start, and stays in the background when it starts this way. Nothing needs to be installed.
- **Pause** hides the pet and restores the normal pointer. The menu bar or tray icon has Open, Pause and Quit.
- **When closed** picks what the X does. **Hide to Dock** (**Hide to tray** on Windows) is the default and keeps the pet running. Click the Dock or tray icon to bring the panel back. **Quit** ends Pawskip right away.

## Pointer support

Only the normal arrow becomes a toy. Text, link, resize, drag and denied pointers keep their exact system shape, and the pet steps aside so it never covers the text you point at. It stays put while you type. Crosshairs, screenshot tools and hidden pointers clear the pet and the toy completely. The original pointer returns on pause and exit.

The pet stays above menus, the taskbar, the Dock and other windows that stay on top. The Windows Start menu and a few other system panels sit on a layer that ordinary programs cannot reach, so they may still cover it.

In games the pet and the toy leave shortly after the pointer is hidden, and return with it. Walking keys, a locked pointer and, on Windows, a full screen program count as playing, not as typing.

On Windows a helper process owns the temporary arrow and restores it even if the main process stops unexpectedly.

## Power

Pawskip is made to stay open all day, on laptops too.

- On battery it draws at most 60 times a second, and at most 30 in low power mode or with energy saver. On Windows it also asks for the efficient processor cores.
- Plugged in, it follows the display. Above 200 Hz the pet still glides on every refresh, but its body is drawn on every other one.
- A pet that sits quietly needs at most 60 drawings a second. Shortly after it falls asleep the letters fade, and then nothing is drawn at all until the mouse moves.
- While a game or a video has hidden the pointer, Pawskip only looks for it now and then.

## Build

```sh
./scripts/mac.sh        # dist/Pawskip.app
./scripts/windows.sh    # cross build from macOS, needs zig and cargo-zigbuild
cargo test --release    # behavior tests, contact sheets in target/
cargo test --release -- --ignored   # icons and the motion study, needs ffmpeg
```

On Windows run `scripts/windows.ps1`.

## Code

| File | Role |
| --- | --- |
| `src/rig.rs` | Software 3D renderer, sticker outline, contour lines and shadow |
| `src/figure.rs` | Skeleton, poses and gaits |
| `src/coat.rs` | Fur patterns, faces and the karakusa collar print |
| `src/wear.rs` | Hats and the bowtie collar |
| `src/model.rs` | Settings, pointer chase and idle timing |
| `src/ui.rs` | Settings panel and playground |
| `src/watch.rs` | When the pet may be on screen |
| `native/macos.m`, `src/windows.rs` | Overlay windows and pointer handling |

The panel font is bundled under the [SIL Open Font License](assets/OFL.txt).

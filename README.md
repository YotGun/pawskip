# Pawskip

A small Rust desktop companion for macOS and Windows 11. A pet chases your pointer, turns to show every side, plays with it, reacts to what you do and naps. The default pet is a fluffy gray brown tabby with a forehead M, white bib and socks, a ringed plume tail and a red bunny ear bowtie bell collar.

[![Pawskip in half a minute, from choosing a pet to its reactions and its nap](docs/Showcase.webp)](docs/Pawskip-Showcase.mp4)

Click the picture for the [full video](docs/Pawskip-Showcase.mp4) in 1080p.

The look and movement of the pet follow the [reference reel](https://www.instagram.com/reel/DhYVuNIBjny/), with reactions modeled on [Cat cursor](https://cat-cursor-xi.vercel.app/) and its [video](https://x.com/bitan_builds/status/2136065279038029899). The collar is modeled on the [PetSoKoo bowtie collar](https://www.amazon.ca/dp/B07J1ZHYVK). All artwork and code here are original.

## Start

Get the latest build from the [releases page](../../releases/latest). Nothing needs to be installed. There is one version with everything in it.

- **Windows 11 x64**. Extract `Pawskip-Windows-x64.zip` and start Pawskip.exe. The build is unsigned, so Windows may warn on the first start. Choose **More info** and then **Run anyway**.
- **macOS 12 or later on Apple silicon or Intel**. Extract `Pawskip-macOS.zip` and open Pawskip. The app is not notarized, so allow it once under **System Settings, Privacy & Security, Open Anyway**.

<img src="docs/Settings.png" width="360" alt="The Pawskip panel with a playground, eight pets, hats, collars and cursors">

The [motion study](docs/Chase.mp4) shows the pet in action. Both are drawn by the shipping code.

## What the pet does

| You | The pet |
| --- | --- |
| Move the pointer | Walks or gallops after it, facing the way it runs |
| Move the pointer quickly | Falls behind, runs to catch up and digs in its heels, or keeps up with **Follow** |
| Click left, right or the middle | Slaps the toy with one paw, the other paw or both, and the toy squashes |
| Hold the button | Keeps its paw on the toy |
| Drag a file, a window or anything else | Leans in with both paws and pushes it along |
| Click quickly | Boxes with both paws in turn |
| Scroll, also sideways | Rolls up into a ball. One notch is a whole roll, and faster scrolling spins it faster |
| Change the volume | Meows louder or quieter, and hushes when you mute |
| Type | Sits up and watches |
| Point at a link | Tilts its head |
| Rest just above the taskbar or the Dock | Sits down on its edge |
| Shake gently, or stroke the pet | Purrs with little hearts |
| Shake hard | Spins, drops on its back with spiral eyes and stars, and gets up dizzy |
| Wait for a busy computer | Sits down with a spinner, where the system shows a busy pointer |
| Go to another display | Runs in from the edge you crossed |
| Stop for one second | Plays a little first, then sits, washes or scratches, yawns and slowly lies down to nap |
| Move again | Wakes with a small hop |

In between it blinks, twitches its ears and looks around. Every coat has its own favorites, and bunnies wash their ears, thump and stand up tall where cats stretch and scratch.

The little games take turns. The pet rolls the toy away with its paws, wiggles and pounces on it, or has a long stretch. The toy always rolls back to the click point.

The toys move as well. The yarn rolls, the mouse runs, the fish swims, the butterfly flaps, the feather rocks as it falls and the ball stretches with speed. Mouse, fish and feather point the way they go. Everything moves at the refresh rate of the display.

## Controls

The panel has three pages.

**Look**

- Pick Tabby, Ginger, Tuxedo, Calico, Siamese, Smoky, Bunny or Snow bunny. The playground at the top runs the real pet, so move and click inside it to play. Left alone for half a minute, it naps to save power.
- Pick **None** or one of eleven hats, from the brown bunny hood to a wizard hat.
- The collar is separate from hats. The red bowtie is on from the start, and there are a blue one, a bell band, a bandana, pearls and **None**.
- Pick the ball, yarn, mouse, fish, feather, butterfly or laser dot as the pointer, or **System** for the usual arrow with a pet that still follows. The center of each toy is the click point.
- Drag the slider to change the pet size from 44 to 140 pixels.

**Habits**

- **Movement** has two ways to go after the pointer. **Chase** is the default, where the pet runs at its own speed and has to catch up. **Follow** always keeps up.
- Idle tricks, dizzy spells, scroll rolls, the voice on volume changes and the typing buddy each have a switch.
- **Sounds** adds soft meows, purrs and a little bell. It is off until you want it.
- **Hide in full screen** sends the pet away while an app fills the display. It is off, because many people like company there.

**App**

- **Colors** follow the system, or stay light or dark. Contrast themes and the wish for less motion are always respected.
- **Start at login** (**Start with Windows**) brings the pet out by itself. Pawskip asks about it once, on the first start, and stays in the background when it starts this way. Nothing needs to be installed.
- **Pause** hides the pet and restores the normal pointer. **Control + Option + P** on a Mac and **Ctrl + Alt + F9** on Windows do the same from every program, and a switch turns the shortcut off. The menu bar or tray icon has Open, Pause and Quit.
- **When closed** picks what the X does. **Hide to Dock** (**Hide to tray** on Windows) is the default and keeps the pet running. Click the Dock or tray icon to bring the panel back. **Quit** ends Pawskip right away.
- **Look for updates** compares your version with the latest release and links to it. Pawskip never does that by itself.

Everything in the panel works with Tab, the arrow keys and Space, and has a name for VoiceOver and Narrator.

## Pointer support

Only the normal arrow becomes a toy. Text, link, resize, drag and denied pointers keep their exact system shape, and the pet steps aside so it never covers the text you point at. It stays put while you type. Crosshairs, screenshot tools and hidden pointers clear the pet and the toy completely. The original pointer returns on pause and exit.

The pet stays above menus, the taskbar, the Dock and other windows that stay on top. The Windows Start menu and a few other system panels sit on a layer that ordinary programs cannot reach, so they may still cover it.

In games the pet and the toy leave shortly after the pointer is hidden, and return with it. Walking keys, a locked pointer and, on Windows, a full screen program that nobody writes in count as playing, not as typing.

On Windows a helper process owns the temporary arrow and restores it even if the main process stops unexpectedly. If the helper is stopped, Pawskip brings the arrow back and starts another one. If something ends both at the same moment, the toy stays until Pawskip starts again or you sign out.

## Privacy

Pawskip collects nothing and has no account. It looks at the place and shape of the pointer, at whether a key was pressed but never at which text you write, and at whether an app fills the display. The settings are one small file on your computer. The only connection goes to GitHub, when you press **Look for updates**.

## Uninstall

- **Windows**. Run `Uninstall Pawskip.cmd` from the archive. It ends Pawskip, turns off its start with Windows and deletes its settings. Then delete the folder.
- **macOS**. Turn off **Start at login**, quit Pawskip, and delete the app and the folder `~/Library/Application Support/Pawskip`.

## Power

Pawskip is made to stay open all day, on laptops too.

- On battery it draws at most 60 times a second, and at most 30 in low power mode or with energy saver. On Windows it also asks for the efficient processor cores.
- Plugged in, it follows the display. Above 200 Hz the pet still glides on every refresh, but its body is drawn on every other one.
- A pet that sits quietly needs at most 60 drawings a second. Shortly after it falls asleep the letters fade, and then nothing is drawn at all until the mouse moves.
- On Windows a toy at rest changes at most ten times a second.
- While a game or a video has hidden the pointer, Pawskip only looks for it now and then.

## Build

```sh
./scripts/mac.sh        # dist/Pawskip.app
./scripts/windows.sh    # cross build from macOS, needs zig and cargo-zigbuild
cargo test --release    # behavior tests, contact sheets in target/
cargo test --release -- --ignored   # icons and the motion study, needs ffmpeg
```

On Windows run `scripts/windows.ps1`. [Release.md](docs/Release.md) covers signing, notarization and the App Store.

## Code

| File | Role |
| --- | --- |
| `src/rig.rs` | Software 3D renderer, sticker outline, contour lines and shadow |
| `src/figure.rs` | Skeleton, poses and gaits |
| `src/coat.rs` | Fur patterns, faces and the karakusa collar print |
| `src/wear.rs` | Hats and collars |
| `src/model.rs` | Settings, pointer chase and idle timing |
| `src/sound.rs` | Meows, purrs and the bell, all computed |
| `src/ui.rs` | Settings panel and playground |
| `src/watch.rs` | When the pet may be on screen |
| `native/macos.m`, `src/windows.rs` | Overlay windows and pointer handling |
| `src/windows/` | Narrator, volume and update check on Windows |

## License

Pawskip is free to use. See [LICENSE](LICENSE) for the terms and [Notices.txt](assets/Notices.txt) for the libraries. The panel font is bundled under the [SIL Open Font License](assets/OFL.txt).

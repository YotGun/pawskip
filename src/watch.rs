//! Decides whether the pet belongs on screen. Both systems describe the
//! pointer with the same flags, so games, typing, drags and screenshots are
//! told apart in one tested place.

/// The pointer changed its place since the last look.
pub const MOVED: u32 = 1;
/// A mouse button is down.
pub const HELD: u32 = 2;
/// The system shows a pointer at all.
pub const VISIBLE: u32 = 4;
/// It is the normal arrow.
pub const ARROW: u32 = 8;
/// It is another everyday pointer, such as text or a link.
pub const KNOWN: u32 = 16;
/// It is a crosshair, as in screenshots.
pub const CROSS: u32 = 32;
pub const BUSY: u32 = 64;
/// A key without a shortcut went down within the last second.
pub const KEYED: u32 = 128;
/// Something only games do, such as locking the pointer in place.
pub const GAME: u32 = 256;
/// The pet is off for another reason, such as a pause.
pub const AWAY: u32 = 512;

/// Answers. Without `SHOW` everything has to go.
pub const SHOW: u32 = 1;
/// The toy takes the place of the arrow.
pub const TOY: u32 = 2;
/// The pet must stand clear of the pointer.
pub const CLEAR: u32 = 4;
/// The pointer is missing for a moment, so nothing should change.
pub const HOLD: u32 = 8;

/// A pointer may be missing this long, in milliseconds, while it changes.
const BLINK: u32 = 120;

#[derive(Default)]
pub struct Watch {
    seen: u32,
    held: bool,
    gripped: bool,
    typing: bool,
    shown: bool,
    last: u32,
}
impl Watch {
    pub fn look(&mut self, now: u32, flags: u32) -> u32 {
        let is = |bit: u32| flags & bit != 0;
        if is(AWAY) {
            *self = Self::default();
            return 0;
        }
        // Whatever was grabbed with the arrow is a drag until the button is
        // up, even when the pointer turns into a copy badge on the way.
        let press = is(HELD) && !self.held;
        self.gripped = is(HELD) && (self.gripped || press && is(VISIBLE) && is(ARROW));
        self.held = is(HELD);
        let fine = is(VISIBLE) && (is(ARROW) || is(KNOWN) || self.gripped && !is(CROSS));

        // Applications hide the pointer while someone types. That is no reason
        // for the pet to leave, so it stays until the mouse is used again.
        let typed = self.typing;
        self.typing = !is(VISIBLE) && !is(MOVED) && !is(HELD) && !is(GAME) && (typed || is(KEYED));
        // The application needs a moment to bring the pointer back.
        if fine || typed && is(MOVED) && !is(GAME) {
            self.seen = now;
        }
        let blink = now.wrapping_sub(self.seen) < BLINK && !is(GAME);
        let hold = !fine && !is(CROSS) && self.shown && (self.typing || blink);
        self.shown = fine || hold;
        if !self.shown {
            return 0;
        }
        if !hold {
            let clear = !is(ARROW) && !is(BUSY) && !self.gripped;
            self.last = if is(ARROW) { TOY } else { 0 } | if clear { CLEAR } else { 0 };
        }
        SHOW | self.last | if hold { HOLD } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const POINTER: u32 = VISIBLE | ARROW;
    /// Looks every eight milliseconds and returns the final answer.
    fn run(w: &mut Watch, t: &mut u32, ms: u32, flags: u32) -> u32 {
        let mut answer = 0;
        for _ in 0..ms.div_ceil(8) {
            *t += 8;
            answer = w.look(*t, flags);
        }
        answer
    }
    fn new() -> (Watch, u32) {
        let (mut w, mut t) = (Watch::default(), 5000);
        assert_eq!(run(&mut w, &mut t, 100, POINTER), SHOW | TOY);
        (w, t)
    }

    #[test]
    fn games_never_get_a_pet() {
        // The pointer vanishes when the game starts.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 200, 0), 0);
        // Walking with the keys looks like typing, but the pet is gone already.
        assert_eq!(run(&mut w, &mut t, 3000, KEYED), 0);
        assert_eq!(run(&mut w, &mut t, 3000, MOVED), 0);
        // A menu with a pointer brings it back, and closing it removes it.
        assert_eq!(run(&mut w, &mut t, 100, POINTER), SHOW | TOY);
        assert_eq!(run(&mut w, &mut t, 200, 0), 0);

        // A key right as the game takes over. The first sign of a game ends it.
        let (mut w, mut t) = new();
        assert_ne!(run(&mut w, &mut t, 300, KEYED), 0);
        assert_eq!(run(&mut w, &mut t, 8, KEYED | GAME), 0);
        assert_eq!(run(&mut w, &mut t, 5000, KEYED), 0);
        // With a sign from the start there is not even a blink.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 8, KEYED | GAME), 0);

        // Turning the camera with a button held down.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 100, POINTER | HELD), SHOW | TOY);
        assert_eq!(run(&mut w, &mut t, 200, HELD), 0);
        assert_eq!(run(&mut w, &mut t, 200, HELD | MOVED), 0);
        // A pointer drawn by the game itself is not an everyday one.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 200, VISIBLE | MOVED), 0);
    }
    #[test]
    fn typing_does_not_flicker() {
        for (pointer, look) in [(POINTER, SHOW | TOY), (VISIBLE | KNOWN, SHOW | CLEAR)] {
            let mut w = Watch::default();
            let mut t = 5000;
            run(&mut w, &mut t, 100, pointer);
            // Some keys, a pause to think and the mouse again. The pointer
            // needs a little longer to come back than the first movement.
            for (ms, flags) in [(900, KEYED), (9000, 0), (400, KEYED), (40, MOVED), (40, 0)] {
                for _ in 0..ms / 8 {
                    t += 8;
                    assert_eq!(w.look(t, flags), look | HOLD);
                }
            }
            assert_eq!(run(&mut w, &mut t, 100, pointer | MOVED), look);
        }
    }
    #[test]
    fn drags_and_captures() {
        let (mut w, mut t) = new();
        run(&mut w, &mut t, 50, POINTER | HELD);
        // The copy badge is unknown, yet this is still the same drag.
        assert_eq!(run(&mut w, &mut t, 500, VISIBLE | HELD | MOVED), SHOW);
        assert_eq!(run(&mut w, &mut t, 500, VISIBLE), 0);
        // Screenshots clear everything at once, even mid typing.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 8, VISIBLE | CROSS), 0);
        assert_eq!(run(&mut w, &mut t, 100, VISIBLE | CROSS | HELD | MOVED), 0);
        let (mut w, mut t) = new();
        run(&mut w, &mut t, 100, KEYED);
        assert_eq!(run(&mut w, &mut t, 8, VISIBLE | CROSS | KEYED), 0);
        // A pause forgets what was going on.
        let (mut w, mut t) = new();
        assert_eq!(run(&mut w, &mut t, 8, AWAY), 0);
        assert_eq!(run(&mut w, &mut t, 8, KEYED), 0);
        assert_eq!(run(&mut w, &mut t, 8, VISIBLE | BUSY | KNOWN), SHOW);
    }
}

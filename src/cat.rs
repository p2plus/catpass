/// The star of the show. Pure ASCII frames, 3–4 lines each, so it fits any
/// terminal. Two idle frames (tail flick), two typing frames (paw), one proud.
pub const IDLE_1: &str = r"
   /\_/\
  ( o.o )
   > ^ <
";

pub const IDLE_2: &str = r"
   /\_/\
  ( o.o )
   > ^ <~,
";

pub const TYPE_1: &str = r"
   /\_/\    ,
  ( o.o )  /
   > ^ < '
";

pub const TYPE_2: &str = r"
   /\_/\    _
  ( o.o )  /
   > ^ < _,'
";

pub const HAPPY: &str = r"
   /\_/\
  ( ^.^ )
   > ^ < *purr*
";

pub fn frame_idle(tick: usize) -> &'static str {
    if tick % 4 < 2 {
        IDLE_1
    } else {
        IDLE_2
    }
}

pub fn frame_typing(tick: usize) -> &'static str {
    if tick.is_multiple_of(2) {
        TYPE_1
    } else {
        TYPE_2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_nonempty_ascii() {
        for f in [IDLE_1, IDLE_2, TYPE_1, TYPE_2, HAPPY] {
            assert!(!f.trim().is_empty());
            assert!(f.chars().all(|c| c.is_ascii() || c == '\n'), "non-ascii in frame");
        }
    }

    #[test]
    fn idle_alternates_on_ticks() {
        assert_eq!(frame_idle(0), frame_idle(1));
        assert_ne!(frame_idle(0), frame_idle(2));
        assert_ne!(frame_typing(0), frame_typing(1));
    }

    #[test]
    fn all_frames_show_a_face() {
        for f in [IDLE_1, IDLE_2, TYPE_1, TYPE_2, HAPPY] {
            assert!(f.contains("/\\_/\\"), "no ears in frame");
        }
    }
}

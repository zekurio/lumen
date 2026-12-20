//! The stand-in player clock.

/// Demo and headless scenes advance on the window clock at the chosen speed.
/// A connected player uses only positions reported by libmpv.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StandIn {
    /// The window clock at the last step. `None` until the first one.
    last: Option<f64>,
    /// Holds the position still until the first key or pointer movement. Debug scenes set it
    /// so headless renders do not drift.
    pub held: bool,
}

impl StandIn {
    /// Moves `position` on to `now` and answers by how many seconds. Paused, held or on the
    /// first step it only notes the time.
    pub fn step(&mut self, now: f64, position: &mut f64, playing: bool, speed: f32) -> f64 {
        let since = self.last.map_or(0.0, |last| (now - last).max(0.0));
        self.last = Some(now);
        if !playing || self.held {
            return 0.0;
        }
        let by = since * f64::from(speed);
        *position += by;
        by
    }
}

#[cfg(test)]
mod tests {
    use super::StandIn;

    #[test]
    fn it_counts_only_while_playing_and_at_the_speed() {
        let mut clock = StandIn::default();
        let mut at = 10.0;
        clock.step(1.0, &mut at, true, 1.0);
        assert_eq!(at, 10.0);
        clock.step(3.0, &mut at, true, 1.0);
        assert_eq!(at, 12.0);
        clock.step(5.0, &mut at, false, 1.0);
        assert_eq!(at, 12.0);
        clock.step(6.0, &mut at, true, 2.0);
        assert_eq!(at, 14.0);
    }

    #[test]
    fn a_held_clock_stands_still() {
        let mut clock = StandIn {
            held: true,
            ..StandIn::default()
        };
        let mut at = 5.0;
        clock.step(0.0, &mut at, true, 1.0);
        clock.step(9.0, &mut at, true, 1.0);
        assert_eq!(at, 5.0);
    }
}

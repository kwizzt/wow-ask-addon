//! Values that move over time, with the usual easing curves. Times are in milliseconds.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Curve(f64, f64, f64, f64);
pub const LINEAR: Curve = Curve(0.0, 0.0, 1.0, 1.0);
pub const OUT: Curve = Curve(0.0, 0.0, 0.58, 1.0);
pub const IN: Curve = Curve(0.42, 0.0, 1.0, 1.0);
pub const IN_OUT: Curve = Curve(0.42, 0.0, 0.58, 1.0);
/// Starts fast and settles gently.
pub const SETTLE: Curve = Curve(0.2, 0.8, 0.2, 1.0);

impl Curve {
    /// The curve's height at x, both 0 to 1.
    pub fn at(self, x: f64) -> f64 {
        if x <= 0.0 || x >= 1.0 || self == LINEAR {
            return x.clamp(0.0, 1.0);
        }
        let point = |a: f64, b: f64, t: f64| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..24 {
            let t = (low + high) / 2.0;
            if point(self.0, self.2, t) < x { low = t } else { high = t }
        }
        point(self.1, self.3, (low + high) / 2.0)
    }
}

/// Goes from 0 to 1 and back once a second.
pub fn breath(now: f64) -> f64 {
    let part = (now / 1000.0).rem_euclid(1.0) * 2.0;
    IN_OUT.at(if part < 1.0 { part } else { 2.0 - part })
}

#[derive(Clone, Copy, Debug)]
pub struct Anim {
    from: f64,
    to: f64,
    start: f64,
    time: f64,
    curve: Curve,
}

impl Anim {
    pub const fn still(value: f64) -> Self {
        Anim { from: value, to: value, start: 0.0, time: 0.0, curve: LINEAR }
    }

    pub fn at(&self, now: f64) -> f64 {
        if self.moving(now) { self.from + (self.to - self.from) * self.curve.at((now - self.start) / self.time) } else { self.to }
    }

    pub fn moving(&self, now: f64) -> bool {
        self.from != self.to && now < self.start + self.time
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    /// Heads for a new value from wherever it is now.
    pub fn go(&mut self, to: f64, now: f64, time: f64, curve: Curve) {
        if to != self.to {
            *self = Anim { from: self.at(now), to, start: now, time, curve };
        }
    }

    pub fn jump(&mut self, to: f64) {
        *self = Anim::still(to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_and_turns_around() {
        assert!((SETTLE.at(0.5) - 0.943).abs() < 0.02 && (IN_OUT.at(0.5) - 0.5).abs() < 1e-4 && OUT.at(1.0) == 1.0);
        let mut a = Anim::still(10.0);
        a.go(20.0, 100.0, 200.0, LINEAR);
        assert_eq!((a.at(100.0), a.at(200.0), a.at(300.0), a.moving(299.0), a.moving(300.0)), (10.0, 15.0, 20.0, true, false));
        a.go(10.0, 200.0, 100.0, LINEAR);
        assert_eq!((a.at(200.0), a.at(250.0), a.at(400.0)), (15.0, 12.5, 10.0));
    }
}

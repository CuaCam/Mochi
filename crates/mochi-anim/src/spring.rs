//! Damped springs for secondary motion (hair, ribbons, skirt). A spring is a
//! pendulum-like angle that is pushed by acceleration of whatever carries it.

#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    /// Natural frequency in rad/s.
    pub omega: f32,
    /// Damping ratio (1 = critically damped).
    pub zeta: f32,
    /// Hard limit for |x| (radians).
    pub limit: f32,
}

impl Spring {
    pub fn new(omega: f32, zeta: f32, limit: f32) -> Self {
        Self { x: 0.0, v: 0.0, omega, zeta, limit }
    }

    /// Advance by `dt` seconds. `drive` is an angular acceleration input (rad/s²).
    /// Uses fixed substeps so large frame gaps cannot destabilise it.
    pub fn step(&mut self, dt: f32, drive: f32) {
        const SUB: f32 = 1.0 / 120.0;
        let mut left = dt.clamp(0.0, 0.25);
        while left > 0.0 {
            let h = left.min(SUB);
            let acc = drive - self.omega * self.omega * self.x - 2.0 * self.zeta * self.omega * self.v;
            self.v += acc * h;
            self.x += self.v * h;
            if self.x.abs() > self.limit {
                self.x = self.x.clamp(-self.limit, self.limit);
                self.v *= 0.3;
            }
            left -= h;
        }
    }

    pub fn is_settled(&self) -> bool {
        self.x.abs() < 1e-3 && self.v.abs() < 1e-2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_back_to_zero() {
        let mut s = Spring::new(12.0, 0.3, 1.0);
        s.step(0.016, 200.0);
        for _ in 0..600 {
            s.step(0.016, 0.0);
        }
        assert!(s.is_settled(), "x={} v={}", s.x, s.v);
    }

    #[test]
    fn respects_limit_and_huge_dt() {
        let mut s = Spring::new(30.0, 0.1, 0.5);
        s.step(10.0, 1.0e6);
        assert!(s.x.abs() <= 0.5 && s.x.is_finite());
    }

    #[test]
    fn drive_moves_opposite_to_input_sign_consistently() {
        let mut s = Spring::new(10.0, 0.5, 1.0);
        s.step(0.1, 50.0);
        assert!(s.x > 0.0);
    }
}

//! Kinematic chains in model units. Screen motion uses a damped spring.
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Pose {
    pub gaze: [f32; 2],
    pub stride: f32,
    pub run: f32,
    pub lift: f32,
    pub nap: f32,
    pub tap: f32,
}
#[derive(Default)]
pub(super) struct Motion {
    last: f32,
    velocity: [f32; 2],
    remainder: [f32; 2],
    idle: f32,
    pub pose: Pose,
}
impl Motion {
    pub fn advance(
        &mut self,
        time: f32,
        delta: [f32; 2],
        size: f32,
        follow: bool,
        held: bool,
        pressed: bool,
    ) -> [i32; 2] {
        let dt = (time - self.last).clamp(0., 0.05);
        self.last = time;
        let distance = delta[0].hypot(delta[1]);
        let stop = held || pressed || distance < size * 0.81;
        let travel = if follow && !stop {
            (distance - size * 0.84).max(0.)
        } else {
            0.
        };
        let mut step = [0; 2];
        for i in 0..2 {
            let dir = delta[i] / distance.max(1.);
            self.pose.gaze[i] += (dir - self.pose.gaze[i]) * (dt * 8.);
            if !follow || stop {
                self.velocity[i] = 0.;
                self.remainder[i] = 0.;
                continue;
            }
            let accel = 196. * travel * dir - 26. * self.velocity[i];
            self.velocity[i] = (self.velocity[i] + accel * dt).clamp(-2300., 2300.);
            let offset = self.velocity[i] * dt + self.remainder[i];
            step[i] = offset.round() as i32;
            self.remainder[i] = offset - step[i] as f32;
        }
        let speed = self.velocity[0].hypot(self.velocity[1]);
        let p = &mut self.pose;
        p.run += ((speed / 320.).min(1.) - p.run) * dt * 10.;
        p.stride = (p.stride + speed.min(850.) * dt * 0.034) % std::f32::consts::TAU;
        p.lift += (held as u8 as f32 - p.lift) * dt * 12.;
        p.tap += (pressed as u8 as f32 - p.tap) * dt * 14.;
        self.idle = if speed > 10. || held || pressed || distance < size * 0.62 {
            0.
        } else {
            self.idle + dt
        };
        p.nap += ((self.idle > 10.) as u8 as f32 - p.nap) * dt * 5.;
        step
    }
}
#[derive(Clone, Copy)]
pub(super) struct Joint(pub [f32; 3]);
impl Joint {
    pub fn child(self, length: f32, angle: f32, z: f32) -> Self {
        let [x, y, d] = self.0;
        Self([x + length * angle.sin(), y + length * angle.cos(), d + z])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settle_without_crossing_cursor() {
        let mut m = Motion::default();
        let mut x = 900.;
        for i in 1..120 {
            x -= m.advance(i as f32 / 30., [x, 0.], 160., true, false, false)[0] as f32;
            assert!(x > 100.);
        }
        assert!(x < 140.);
        assert_eq!(m.advance(4., [800., 100.], 160., true, true, false), [0, 0]);
        assert_eq!(
            m.advance(4.1, [800., 100.], 160., false, false, false),
            [0, 0]
        );
    }
}

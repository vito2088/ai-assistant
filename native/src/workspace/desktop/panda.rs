use super::rig::{Joint, Pose};
use assistant_pet_render::Frame;
#[cfg(test)]
fn render(n: usize, t: f32, ai: bool) -> Vec<u32> {
    draw(n, t, ai, Pose::default(), 0, 0)
}
#[cfg(test)]
fn draw(n: usize, t: f32, ai: bool, pose: Pose, coat: u8, scarf: u8) -> Vec<u32> {
    let mut f = Frame::new(n);
    draw_into(&mut f, t, ai, pose, coat, scarf);
    f.pixels().to_vec()
}
pub(super) fn draw_into(f: &mut Frame, t: f32, ai: bool, pose: Pose, coat: u8, scarf: u8) {
    f.clear();
    let (rust, mask, cocoa, cream, tip) = match coat {
        1 => (0xd98953, 0xa85236, 0x59332b, 0xfff1d4, 0xffcd92),
        2 => (0xa58abb, 0x6a5887, 0x39324e, 0xfff3f5, 0xe3cef8),
        3 => (0x7390aa, 0x435c79, 0x273246, 0xeaf9ff, 0xb1d8ef),
        _ => (0xf06732, 0xb83e24, 0x49282b, 0xfff1da, 0xffb478),
    };
    let blue = match scarf {
        1 => 0x259e92,
        2 => 0xe34862,
        3 => 0xffb21c,
        _ => 0x5151bd,
    };
    let sway = (t * 1.55).sin();
    let breath = (t * 2.3).sin();
    let bob =
        pose.tap * 4. + pose.nap * 7. - pose.run * pose.stride.sin().abs() * 4. - pose.lift * 4.;
    let spine = Joint([90., 111. + bob, 0.]);
    let mut tail = Joint([78., 130., -31.]);
    for i in 0..=21 {
        let u = i as f32 / 21.;
        let bend = -1.47 - 1.73 * u
            + 0.15 * (t * 2. - u * 2.).sin()
            + 0.19 * pose.run * (pose.stride - u * 4.).sin()
            + 0.08 * pose.nap;
        if i > 0 {
            tail = tail.child(3.42, bend, 0.);
        }
        let r = 14. + 5. * (u * 2.5).sin();
        f.ball(tail.0, [r, r, r], if (i / 4) % 2 == 0 { mask } else { tip });
    }
    f.ball(spine.0, [36., 38., 28.], rust);
    f.ball([90., 117. + bob, 8.], [26., 30., 24.], cocoa);
    for side in [-1., 1.] {
        for front in [false, true] {
            let sign = if front { side } else { -side };
            let stride = sign * pose.run * pose.stride.sin();
            let swing = pose.lift * (t * 5. + side).sin() * 0.32;
            let root = if front {
                Joint([90. + side * 14., 104. + bob, 27.])
            } else {
                Joint([90. + side * 24., 116. + bob, 3.])
            };
            let elbow = root.child(
                if front { 18. } else { 12. },
                side * 0.19 + stride * 0.54 + swing,
                4.,
            );
            let paw = elbow.child(
                if front { 19. } else { 10. },
                -side * 0.24 + stride * 0.82 + swing,
                5.,
            );
            let r = if front { 10. } else { 14. };
            let mut end = paw.0;
            end[1] -= stride.max(0.) * 7. + pose.nap * 3.;
            end[0] += side * pose.nap * 6.;
            for (start, finish) in [(root.0, elbow.0), (elbow.0, end)] {
                for j in 0..4 {
                    let u = j as f32 / 4.;
                    f.ball(
                        std::array::from_fn(|k| start[k] + (finish[k] - start[k]) * u),
                        [r, r, r],
                        cocoa,
                    );
                }
            }
            f.ball(end, [r + 2., 10., r + 1.], cocoa);
            for p in [-1., 0., 1.] {
                f.ball(
                    [end[0] + p * 5., end[1] + 3., end[2] + r - 1.],
                    [3.6, 4., 3.],
                    0x795052,
                );
            }
        }
    }
    if scarf != 4 {
        f.ball([108. + sway * 2., 109. + bob, 36.], [9., 17., 6.], blue);
        f.ball([90., 94. + breath + bob, 28.], [40., 12., 19.], blue);
        for (a, b) in [(6., 2.), (2., 6.)] {
            f.ball([109., 96. + breath + bob, 47.], [a, b, 2.], 0xffffff);
        }
    }
    let y = (55. + breath * 1.4 + bob + pose.nap * 5. + pose.gaze[1] * 2.).max(49.);
    let turn = 0.06 * (t * 0.84).sin() + pose.gaze[0] * 0.27;
    let (sn, cs) = turn.sin_cos();
    let mut head = |x: f32, h: f32, z: f32, r, color| {
        f.ball(
            [
                90. + cs * x + sn * z,
                y + h + x * (sway * 0.035 + pose.nap * 0.12 + pose.tap * 0.085),
                15. + cs * z - sn * x,
            ],
            r,
            color,
        )
    };
    for s in [-1., 1.] {
        let ear = 36. + pose.nap * 4. + pose.tap * 3. + (t * 6. + s).sin().max(0.).powi(10) * 2.;
        head(s * ear, -27. + pose.nap * 5., -6., [17., 19., 12.], cream);
        head(s * ear, -27. + pose.nap * 5., 1., [11., 13., 9.], 0x9b5243);
    }
    head(0., 0., 0., [49., 40., 38.], rust);
    for s in [-1., 1.] {
        head(33. * s, 11., 15., [18., 19., 15.], cream);
        head(19. * s, 10., 25., [15., 17., 11.], mask);
        head(16. * s, -12., 33., [7., 4.6, 4.], cream);
        head(22. * s, 20., 29., [14., 9., 5.], cream);
        let blink = if pose.nap > 0.5 || pose.tap > 0.3 || t % 4.3 < 0.16 {
            0.95
        } else {
            8.
        };
        head(18. * s, 4., 36., [7., blink, 5.], 0x241923);
        if blink > 1. {
            head(18. * s - 1.5, 1., 40.5, [1.9, 1.9, 1.], 0xffffff);
        }
    }
    head(0., 17., 35., [19., 14., 11.], cream);
    head(0., 21., 45., [6., 5., 2.], cocoa);
    if pose.nap < 0.5 {
        head(0., 23., 46., [4., 3., 1.5], 0xff8693);
    }
    for s in [-1., 1.] {
        head(5. * s, 16., 44., [7., 5., 4.], cream);
    }
    head(0., 12., 48., [5.6, 3.8, 3.], 0x38252a);
    if ai {
        f.ball([139., 25., 80.], [12., 12., 6.], 0x4052ff);
        for (a, b) in [(7., 2.), (2., 7.)] {
            f.ball([139., 25., 87.], [a, b, 1.], 0xffffff);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transparent_animated_model() {
        let a = render(160, 1., false);
        assert_eq!(a[0], 0);
        assert_ne!(a[54 * 160 + 90], 0);
        assert_ne!(a, render(160, 2., false));
        assert_ne!(a, render(160, 1., true));
        if let Ok(path) = std::env::var("PET_PREVIEW") {
            let mut img = image::RgbaImage::new(640, 160);
            for style in 0..4 {
                let mut pose = Pose::default();
                match style {
                    1 => {
                        pose.run = 1.;
                        pose.stride = 1.;
                        pose.gaze = [0.8, 0.];
                    }
                    2 => pose.nap = 1.,
                    3 => pose.lift = 1.,
                    _ => {}
                }
                let frame = draw(160, 1., false, pose, style, style);
                for (i, p) in frame.iter().enumerate() {
                    img.put_pixel(
                        style as u32 * 160 + i as u32 % 160,
                        i as u32 / 160,
                        image::Rgba(p.rotate_left(8).to_be_bytes()),
                    );
                }
            }
            img.save(path).unwrap();
        }
    }
}

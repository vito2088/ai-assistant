//! Orthographic ray intersections with ellipsoids, in model coordinates (y down).
//! Each part contributes its nearest surface, normal and material to a depth buffer.

pub struct Frame {
    n: usize,
    pixels: Vec<u32>,
    depth: Vec<f32>,
}
impl Frame {
    pub fn new(n: usize) -> Self {
        assert!((1..=512).contains(&n));
        Self {
            n,
            pixels: vec![0; n * n],
            depth: vec![f32::NEG_INFINITY; n * n],
        }
    }
    pub fn clear(&mut self) {
        self.pixels.fill(0);
        self.depth.fill(f32::NEG_INFINITY);
    }
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
    pub fn ball(&mut self, [x, y, z]: [f32; 3], [a, b, c]: [f32; 3], rgb: u32) {
        let k = self.n as f32 / 160.;
        let edge = |v: f32| (v * k).ceil().clamp(0., self.n as f32) as usize;
        for j in edge(y - b)..edge(y + b) {
            let v = (j as f32 / k - y) / b;
            let span = 1. - v * v;
            if span <= 0. {
                continue;
            }
            let half = a * span.sqrt();
            for i in edge(x - half)..edge(x + half) {
                let u = (i as f32 / k - x) / a;
                let d = 1. - u * u - v * v;
                if d <= 0. {
                    continue;
                }
                let w = d.sqrt();
                let index = j * self.n + i;
                let depth = z + w * c;
                if depth <= self.depth[index] {
                    continue;
                }
                self.depth[index] = depth;
                let (nx, ny, nz) = (u / a, v / b, w / c);
                let light =
                    (-0.36 * nx - 0.68 * ny + 0.63 * nz) / (nx * nx + ny * ny + nz * nz).sqrt();
                let grain = ((i * 1973 ^ j * 9277 ^ i * j * 31) % 31) as f32 / 420.;
                let shade = 0.68 + 0.38 * light.max(-0.4) + grain;
                let rim = 36. * (1. - w) * (1. - w) * (1. - w);
                let ch = |shift: u32| {
                    ((((rgb >> shift) & 255) as f32 * shade + rim).min(255.) as u32) << shift
                };
                self.pixels[index] = 0xff000000 | ch(16) | ch(8) | ch(0);
            }
        }
    }
}

//! Shared indexed street effects. Scene-specific geometry and inks stay with the art.
use crate::{
    HEIGHT, WIDTH,
    effects::{FALL, HAZE, LIGHT, dot, noise, run},
    weather::Conditions,
};
type Canvas = [u8; WIDTH * HEIGHT];

pub(super) struct Puddles {
    pub mask: &'static [u8; WIDTH * (HEIGHT - 140)],
    pub reflected_row: fn(usize, usize) -> usize,
    pub reflect: fn(u8) -> u8,
    pub lamp: fn(usize) -> (usize, usize),
    pub gold: [u8; 2],
}

impl Puddles {
    pub fn draw(&self, p: &mut Canvas, c: Conditions, tick: usize) {
        let pools = self.mask;
        for (i, &water) in pools.iter().enumerate() {
            if water == 0 {
                continue;
            }
            let x = i % WIDTH;
            let y = 140 + i / WIDTH;
            let top = i < WIDTH || pools[i - WIDTH] == 0;
            let bottom = pools.get(i + WIDTH) != Some(&1);
            let grain = noise(y * 11 + x / 11);
            let ink = if c.frozen {
                // Long, motionless slashes of reflected sky under a frosted rim.
                if top || (x + 3 * y) % 59 < 2 {
                    LIGHT
                } else if bottom || grain.is_multiple_of(7) {
                    10
                } else if (x + 3 * y) % 59 < 9 {
                    3
                } else {
                    2
                }
            } else {
                let sy = (self.reflected_row)(x, y);
                let wave = (tick / 2 + grain % 24) % 24;
                let dx = match wave {
                    0..=2 => -1,
                    11..=13 => 1,
                    _ => 0,
                };
                let sx = x.saturating_add_signed(dx).min(WIDTH - 1);
                let sample = p[sy * WIDTH + sx];
                let reflected = (self.reflect)(sample);
                // Break the lantern reflections into vertical strings of gold.
                let (lamp, center) = (self.lamp)(x);
                let d = y.abs_diff(center);
                let shimmer = (tick / 3 + noise(y + lamp)) % 16;
                if d < 18
                    && sx.abs_diff(lamp) <= usize::from(d < 11) + usize::from(shimmer < 3)
                    && shimmer < 14
                {
                    if d < 6 && shimmer < 11 {
                        self.gold[1]
                    } else {
                        self.gold[0]
                    }
                } else if top && !grain.is_multiple_of(3) {
                    HAZE
                } else if bottom {
                    8
                } else {
                    reflected
                }
            };
            p[140 * WIDTH + i] = ink;
        }
        if c.frozen {
            return;
        }
        // Rain impacts spread into broken ellipses, clipped to the wet pixels.
        for n in 0..(30 + (c.intensity * 90.0) as usize) {
            let t = (tick + n * 7) % 192;
            let seed = n * 12 + t / 16;
            let x = 5 + noise(700 + seed) % 246;
            let y = 2 + noise(3000 + seed) % 46;
            let at = y * WIDTH + x;
            if pools[at] == 0 {
                continue;
            }
            let age = t % 16;
            let r = age / 3;
            // Refract a narrow strip across the expanding ring before painting
            // the highlights. Always read the adjacent row inside this pool.
            if r >= 2 {
                for j in at - r + 1..at + r {
                    if pools[j] == 1 && pools[j - WIDTH] == 1 {
                        p[140 * WIDTH + j] = p[139 * WIDTH + j];
                    }
                }
            }
            let mut mark = |j| {
                if pools[j] == 1 {
                    p[140 * WIDTH + j] = if age < 3 {
                        LIGHT
                    } else if age < 9 {
                        FALL
                    } else {
                        10
                    };
                }
            };
            mark(at - r);
            mark(at + r);
            if r > 1 {
                for j in at + 1 - r..at + r - 1 {
                    mark(j + WIDTH);
                }
                mark(at - WIDTH);
            }
        }
    }
}

// Interpolate a fixed height field in shallow perspective. Patches grow out
// from the same low spots and recede in reverse; neither time nor phase is a seed.
pub(super) fn settled(x: usize, y: usize, cover: u8) -> bool {
    if cover == 0 || cover == 255 {
        return cover == 255;
    }
    let cell = |u, v| noise(u + v * 37) % 256;
    let u = x / 13;
    let v = y / 5;
    let row = |j| (cell(u, j) * (13 - x % 13) + cell(u + 1, j) * (x % 13)) / 13;
    let height = (row(v) * (5 - y % 5) + row(v + 1) * (y % 5)) / 5;
    let edge = noise(x / 3 + y * WIDTH) % 21;
    height + edge < 42 + usize::from(cover) * 3 / 4
}

pub(super) struct Walkers {
    pub coats: [(u8, u8); 3],
    pub shadow: u8,
    pub skin: u8,
    pub paths: fn(i32, i32) -> i32,
}

impl Walkers {
    pub fn draw(&self, p: &mut Canvas, tick: usize) {
        // Both wrap off canvas. Scale stride, height and contact shadow with depth.
        for ((offset, dir), (coat, shade)) in
            [(42, 1), (55, 1), (32, -1)].into_iter().zip(self.coats)
        {
            let t = ((tick + offset) % 192) as i32;
            let progress = t * 3 / 2;
            let x = if dir == 1 {
                progress - 16
            } else {
                271 - progress
            };
            let y = (self.paths)(dir, progress);
            let leg = (y - 117) / 5;
            let step = if dir == 1 { 6 } else { 8 };
            let bob = i32::from((t % step - step / 2).abs() < 2);
            let hip = y - leg + 1 - bob;
            let neck = hip - leg + 1;
            run(p, x - 4, y, leg + 6, self.shadow);
            run(p, x + 2, y + 1, leg, self.shadow);
            // During the stance half of each cycle subtract exactly the distance
            // travelled, planting the boot. Bend the free knee on the return.
            let mut arm = 0;
            for side in [0, 1] {
                let gait = (t + side * step) % (2 * step);
                let reach = step * 3 / 4 - (progress - (t - gait) * 3 / 2);
                let swing = if gait <= step {
                    reach
                } else {
                    -reach - step * 3 / 2
                };
                let lift = if gait > step {
                    2 - i32::from((gait - step * 3 / 2).abs() > 1)
                } else {
                    0
                };
                let shin = y - hip - lift;
                let knee = swing / 2 + lift;
                for j in 0..=shin {
                    let dx = if j * 2 <= shin {
                        knee * j * 2 / shin
                    } else {
                        knee + (swing - knee) * (j * 2 - shin) / shin
                    };
                    run(
                        p,
                        x - 1 + dir * dx,
                        hip + j,
                        2,
                        if side == 0 { 6 } else { 7 },
                    );
                }
                run(p, x + dir * swing - 1 + dir, y - lift, 3, 6);
                arm = -dir * swing * 2 / 3;
            }
            let w = leg / 3;
            for j in 0..leg {
                let half = w + i32::from(j > leg - 3) - i32::from(j == 0);
                run(p, x - half, neck + j, half * 2 + 1, shade);
                run(p, x - half + 1, neck + j, half * 2 - 1, coat);
                if j > 0 {
                    run(
                        p,
                        x - 1 + arm * j / leg,
                        neck + j,
                        2,
                        if j == leg - 1 { self.skin } else { shade },
                    );
                }
            }
            run(
                p,
                x - w,
                neck,
                2 * w + 1,
                if dir == 1 {
                    self.coats[2].0
                } else {
                    self.coats[0].0
                },
            );
            for j in 1..=w + 3 {
                let half = w - i32::from(j == w + 3 || j == 1);
                run(p, x - half, neck - j, half * 2 + 1, 6);
                if j <= w + 1 {
                    run(p, x + dir - w / 2, neck - j, w, self.skin);
                }
            }
            if coat == self.coats[1].0 {
                run(p, x - w - 1, neck - 4, 2, 6);
            }
            if dir == -1 {
                dot(p, x - 2, neck - 3, 6);
                dot(p, x - 3, neck - 2, self.skin);
                run(p, x - w - 1, neck - w - 2, 2 * w + 2, self.coats[0].0);
                run(p, x - 2, neck - w - 3, 5, self.coats[0].1);
            }
        }
    }
}

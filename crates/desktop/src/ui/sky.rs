use image::{Rgba, RgbaImage, imageops::FilterType};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::f64::consts::TAU;

struct Star {
    x: f64,
    y: f64,
    radius: f64,
    alpha: f64,
    phase: f64,
    speed: f64,
}

pub struct Sky {
    base: RgbaImage,
    mark: RgbaImage,
    stars: Vec<Star>,
    next: f64,
}

impl Sky {
    pub fn new() -> Self {
        // Same seed, distribution and celestial pole as the Orbit preview.
        let mut seed = 947_u64;
        let mut random = || {
            seed = seed * 16807 % 2147483647;
            seed as f64 / 2147483647.
        };
        let stars = (0..2600)
            .map(|_| Star {
                x: random() * 1040. - 520.,
                y: random() * 1040. - 520.,
                radius: 0.42 + random().powi(5) * 1.36,
                alpha: 0.24 + random() * 0.7,
                phase: random() * TAU,
                speed: TAU / (3. + random() * 5.),
            })
            .collect();
        Self {
            base: RgbaImage::default(),
            mark: RgbaImage::default(),
            stars,
            next: 0.35,
        }
    }

    fn resize(&mut self, width: u32) {
        let px = |v: f64| (v * width as f64 / 382.).round() as u32;
        let resize = |bytes: &[u8], w, h| {
            image::load_from_memory(bytes)
                .unwrap()
                .resize_exact(px(w), px(h), FilterType::Lanczos3)
                .into_rgba8()
        };
        self.mark = resize(include_bytes!("../../../../ans-orbit.png"), 84., 36.);
        let ridge = resize(include_bytes!("../../../../ridge.png"), 268., 54.);
        self.base = RgbaImage::from_pixel(width, px(66.), Rgba([21, 21, 23, 255]));
        let top = self.base.height() - ridge.height();
        for (x, y, p) in ridge.enumerate_pixels() {
            let u = x as f64 / ridge.width() as f64;
            let v = y as f64 / ridge.height() as f64;
            let fade = (u / 0.24).min((1. - u) / 0.17).min(1.)
                * (v / 0.41).min((1. - v) / 0.29).min(1.)
                * 0.73;
            let bg = self.base.get_pixel_mut(x + px(104.), y + top);
            for i in 0..3 {
                bg[i] = (bg[i] as f64 * (1. - fade) + p[i] as f64 * fade).round() as u8;
            }
        }
    }

    fn render(&mut self, t: f64, width: u32) -> RgbaImage {
        let width = width.clamp(64, 4096);
        if self.base.width() != width {
            self.resize(width);
        }
        let mut out = self.base.clone();
        let scale = width as f64 / 382.;
        // About 1.75 pixels per second at 100 pixels from the pole.
        let (sin, cos) = t.to_radians().sin_cos();
        for (i, star) in self.stars.iter().enumerate() {
            let u = (341. + cos * star.x - sin * star.y) / 800.;
            let v = (34. + sin * star.x + cos * star.y) / 200.;
            if !(0.0..1.).contains(&u) || !(-0.03..0.75).contains(&v) {
                continue;
            }
            let fade = (u / 0.24)
                .min((1. - u) / 0.17)
                .min((0.75 - v) / 0.35)
                .min(1.);
            let pulse = if i % 2 == 0 {
                1. + 0.32 * (star.phase + t * star.speed).sin()
            } else {
                1.
            };
            let x = (104. + 268. * u) * scale;
            let y = 66. * v * scale;
            let radius = (star.radius * scale / 3.).max(0.38);
            let light = 232. * fade * (star.alpha * pulse).min(1.) * radius.min(1.);
            // Smooth fractional coverage keeps slow motion visible between pixels.
            let reach = radius + 0.6;
            for py in (y - reach) as u32..((y + reach).ceil() as u32).min(out.height()) {
                for px in (x - reach) as u32..((x + reach).ceil() as u32).min(width) {
                    let d = (px as f64 + 0.5 - x).hypot(py as f64 + 0.5 - y);
                    let amount = (light * (reach - d).clamp(0., 1.)).round() as u8;
                    for channel in &mut out.get_pixel_mut(px, py).0[..3] {
                        *channel = channel.saturating_add(amount);
                    }
                }
            }
        }
        if t > self.next + 1.6 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos();
            self.next = t + 45. + nanos as f64 * 4.5e-8;
        }
        let beam = (t - self.next) * 77. - 13.;
        let left = (9. * scale).round() as u32;
        let top = (15. * scale).round() as u32;
        for (x, y, p) in self.mark.enumerate_pixels() {
            let distance = (x as f64 + y as f64 * 0.36) / scale - beam;
            let shine = (1. - distance.abs() / 13.).max(0.);
            let intensity = (184. + 50. * shine) * p[3] as f64 / 255.;
            for channel in &mut out.get_pixel_mut(x + left, y + top).0[..3] {
                *channel = channel.saturating_add(intensity.round() as u8);
            }
        }
        out
    }

    pub fn frame(&mut self, t: f64, width: u32) -> Image {
        let out = self.render(t, width);
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            out.as_raw(),
            out.width(),
            out.height(),
        ))
    }
}

#[test]
#[ignore = "generate a 20 fps Orbit preview strip for visual review"]
fn orbit_preview() {
    let mut sky = Sky::new();
    let mut strip = RgbaImage::new(609, 105 * 120);
    for frame in 0..120 {
        let image = sky.render(frame as f64 / 20., 609);
        image::imageops::replace(&mut strip, &image, 0, 105 * frame);
    }
    strip.save("../../target/orbit-preview.png").unwrap();
}

#[test]
fn orbit_launch_and_idle() {
    for width in [460, 609, 761, 914, 1218] {
        let mut sky = Sky::new();
        let start = sky.render(0., width);
        let sweep = sky.render(1.1, width);
        let idle = sky.render(12., width);
        assert_eq!(start.width(), width);
        let mut mark = false;
        let mut stars = false;
        for (x, y, p) in start.enumerate_pixels() {
            if x < width / 4 {
                mark |= p != sweep.get_pixel(x, y);
                assert_eq!(p, idle.get_pixel(x, y));
            } else if y < start.height() / 2 {
                stars |= p != idle.get_pixel(x, y);
            } else if y > start.height() * 4 / 5 {
                assert_eq!(p, idle.get_pixel(x, y));
            }
        }
        assert!(mark && stars);
    }
}

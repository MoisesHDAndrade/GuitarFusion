//! Simulação de gabinete 4x12 e filtro de médios (biquads RBJ).
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f32, b1: f32, b2: f32, a1: f32, a2: f32,
    z1: f32, z2: f32,
}

impl Biquad {
    fn from_raw(b: [f32; 3], a: [f32; 3]) -> Self {
        Self { b0: b[0] / a[0], b1: b[1] / a[0], b2: b[2] / a[0],
               a1: a[1] / a[0], a2: a[2] / a[0], z1: 0.0, z2: 0.0 }
    }

    pub fn peak(rate: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        let w = TAU * freq / rate;
        let alpha = w.sin() / (2.0 * q);
        let amp = 10.0_f32.powf(gain_db / 40.0);
        Self::from_raw(
            [1.0 + alpha * amp, -2.0 * w.cos(), 1.0 - alpha * amp],
            [1.0 + alpha / amp, -2.0 * w.cos(), 1.0 - alpha / amp],
        )
    }

    fn pass(rate: f32, freq: f32, high: bool) -> Self {
        let w = TAU * freq / rate;
        let alpha = w.sin() / (2.0 * FRAC_1_SQRT_2);
        let c = w.cos();
        let b = if high {
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0]
        } else {
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0]
        };
        Self::from_raw(b, [1.0 + alpha, -2.0 * c, 1.0 - alpha])
    }

    /// Troca os coeficientes sem zerar o estado (evita estalos).
    pub fn retune(&mut self, other: Biquad) {
        let (z1, z2) = (self.z1, self.z2);
        *self = other;
        self.z1 = z1;
        self.z2 = z2;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

pub struct Cab {
    stages: [Biquad; 6],
}

impl Cab {
    pub fn new(rate: f32) -> Self {
        Self {
            stages: [
                Biquad::pass(rate, 80.0, true),
                Biquad::peak(rate, 120.0, 1.0, 3.0),
                Biquad::peak(rate, 420.0, 1.0, -3.0),
                Biquad::peak(rate, 2500.0, 1.0, 3.0),
                Biquad::pass(rate, 5200.0, false),
                Biquad::pass(rate, 5200.0, false),
            ],
        }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        self.stages.iter_mut().fold(x, |s, f| f.process(s))
    }
}

use crate::AudioEffect;

pub struct Gain {
    factor: f32,
}

impl Gain {
    pub fn new(factor: f32) -> Self {
        Self { factor }
    }

    pub fn factor(&self) -> f32 {
        self.factor
    }

    pub fn set_factor(&mut self, factor: f32) {
        self.factor = factor;
    }
}

impl AudioEffect for Gain {
    fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            *sample *= self.factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_scales_samples() {
        let mut gain = Gain::new(0.5);
        let mut buffer = [1.0_f32, -0.5, 0.0, 0.8];

        gain.process(&mut buffer);
        assert_eq!(buffer, [0.5_f32, -0.25, 0.0, 0.4]);
    }
}

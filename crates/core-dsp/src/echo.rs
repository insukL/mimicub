use crate::AudioEffect;

pub struct Echo {
    buffer: Vec<f32>,
    cursor: usize,
    decay: f32,
}

impl Echo {
    pub fn new(delay_samples: usize, decay: f32) -> Self {
        Self {
            buffer: vec![0.0; delay_samples],
            cursor: 0,
            decay,
        }
    }
}

impl AudioEffect for Echo {
    fn process(&mut self, samples: &mut [f32]) {
        if self.buffer.is_empty() {
            return;
        }

        for sample in samples {
            let delayed = self.buffer[self.cursor];
            let out = delayed * self.decay;

            *sample += out;
            self.buffer[self.cursor] = *sample;

            self.cursor += 1;
            if self.cursor >= self.buffer.len() {
                self.cursor = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_repeats_impluse_with_decay() {
        let mut echo = Echo::new(2, 0.5);
        let mut samples = [1.0_f32, 0.0, 0.0, 0.0, 0.0, 0.0];

        echo.process(&mut samples);
        assert_eq!(samples, [1.0, 0.0, 0.5, 0.0, 0.25, 0.0]);
    }

    #[test]
    fn echo_persists_across_chunks() {
        // 실제 마이크처럼 조각(chunk)이 여러 번 나뉘어 들어와도 메아리가 이어지는지 검증
        let mut echo = Echo::new(2, 0.5);
        let mut chunk1 = [1.0_f32, 0.0];
        let mut chunk2 = [0.0_f32, 0.0];

        echo.process(&mut chunk1);
        echo.process(&mut chunk2);

        assert_eq!(chunk1, [1.0, 0.0]);
        assert_eq!(chunk2, [0.5, 0.0]);
    }

    #[test]
    fn echo_zero_delay_is_safe() {
        // 포스트잇 0장일 때 패닉(강제종료) 없이 원본이 그대로 나오는지 검증
        let mut echo = Echo::new(0, 0.5);
        let mut samples = [0.3_f32, -0.7];

        echo.process(&mut samples);
        assert_eq!(samples, [0.3, -0.7]);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspPreset {
    pub gain: f32,
    pub noise_gate_threshold: f32,
    pub pitch_shift: f32,
    pub formant_shift: f32,
    pub echo_delay_ms: f32,
    pub echo_decay: f32,
}

impl Default for DspPreset {
    fn default() -> Self {
        Self {
            gain: 1.0,
            noise_gate_threshold: 0.0,
            pitch_shift: 1.0,
            formant_shift: 1.0,
            echo_delay_ms: 0.0,
            echo_decay: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_is_copy_and_has_clean_defaults() {
        let p1 = DspPreset::default();
        let p2 = p1;

        assert_eq!(p1, p2);
        assert_eq!(p1.gain, 1.0);
        assert_eq!(p1.echo_decay, 0.0);
    }
}

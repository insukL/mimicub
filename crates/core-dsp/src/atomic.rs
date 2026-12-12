use std::sync::atomic::{AtomicU32, Ordering};

pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    pub fn new(value: f32) -> Self {
        Self {
            bits: AtomicU32::new(value.to_bits()),
        }
    }

    pub fn get(&self) -> f32 {
        let raw = self.bits.load(Ordering::Relaxed);
        f32::from_bits(raw)
    }

    pub fn set(&self, value: f32) {
        self.bits.store(value.to_bits(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn atomic_f32_mutates_across_threads_without_mut() {
        let volume = Arc::new(AtomicF32::new(1.0));
        let volume_for_ui = Arc::clone(&volume);

        thread::spawn(move || {
            volume_for_ui.set(0.25);
        })
        .join()
        .unwrap();

        assert_eq!(volume.get(), 0.25);
    }
}

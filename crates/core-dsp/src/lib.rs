pub mod atomic;
pub mod echo;
pub mod gain;
pub mod preset;
/// 이펙트 정보 전달 및 레이턴시를 위한 가변 참조
pub trait AudioEffect {
    fn process(&mut self, samples: &mut [f32]);
}

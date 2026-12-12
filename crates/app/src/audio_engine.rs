//! 실시간 오디오 엔진 공유 상태(Lock-free) 및 `cpal` + `rtrb` 세션 관리.
//!
//! Layer 3(UI) ↔ Layer 1(오디오 스레드) 통신은 오직 `AtomicF32`/`AtomicBool`과
//! `rtrb` 링버퍼만 사용하여 Real-Time Safety를 보장합니다.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use core_dsp::AudioEffect;
use core_dsp::atomic::AtomicF32;
use core_dsp::echo::Echo;
use core_dsp::gain::Gain;
use core_dsp::preset::DspPreset;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, Stream, StreamConfig};
use rtrb::RingBuffer;

/// 실행 중인 오디오(또는 Mock) 세션 핸들.
/// Drop 시 스트림/워커가 안전하게 종료됩니다.
pub trait AudioSession: Send {
    fn status_summary(&self) -> String;
}

/// UI 스레드와 실시간 오디오 스레드가 락 없이 공유하는 DSP 파라미터 묶음.
pub struct SharedDspParams {
    pub bypass_all: AtomicBool,
    pub gain: AtomicF32,

    pub noise_gate_enabled: AtomicBool,
    pub noise_gate_threshold: AtomicF32,

    pub pitch_enabled: AtomicBool,
    pub pitch_shift: AtomicF32,
    pub formant_shift: AtomicF32,

    pub echo_enabled: AtomicBool,
    pub echo_delay_ms: AtomicF32,
    pub echo_decay: AtomicF32,

    pub rhythm_enabled: AtomicBool,
    pub rhythm_bpm: AtomicF32,
    pub rhythm_depth: AtomicF32,

    /// 실시간 입력/출력 피크 레벨 (0.0 ~ 1.0, VU 미터 표시용)
    pub input_peak: AtomicF32,
    pub output_peak: AtomicF32,
}

impl Default for SharedDspParams {
    fn default() -> Self {
        let preset = DspPreset::default();
        Self {
            bypass_all: AtomicBool::new(false),
            gain: AtomicF32::new(preset.gain),
            noise_gate_enabled: AtomicBool::new(false),
            noise_gate_threshold: AtomicF32::new(0.02),
            pitch_enabled: AtomicBool::new(false),
            pitch_shift: AtomicF32::new(preset.pitch_shift),
            formant_shift: AtomicF32::new(preset.formant_shift),
            echo_enabled: AtomicBool::new(true),
            echo_delay_ms: AtomicF32::new(350.0),
            echo_decay: AtomicF32::new(0.45),
            rhythm_enabled: AtomicBool::new(false),
            rhythm_bpm: AtomicF32::new(120.0),
            rhythm_depth: AtomicF32::new(0.5),
            input_peak: AtomicF32::new(0.0),
            output_peak: AtomicF32::new(0.0),
        }
    }
}

impl SharedDspParams {
    /// `DspPreset`의 모든 수치를 Lock-free 파라미터에 일괄 반영합니다.
    pub fn apply_preset(&self, preset: &DspPreset) {
        self.gain.set(preset.gain);
        self.noise_gate_threshold.set(preset.noise_gate_threshold);
        self.noise_gate_enabled
            .store(preset.noise_gate_threshold > 0.001, Ordering::Relaxed);
        self.pitch_shift.set(preset.pitch_shift);
        self.formant_shift.set(preset.formant_shift);
        self.pitch_enabled.store(
            (preset.pitch_shift - 1.0).abs() > 0.01 || (preset.formant_shift - 1.0).abs() > 0.01,
            Ordering::Relaxed,
        );
        self.echo_delay_ms.set(preset.echo_delay_ms);
        self.echo_decay.set(preset.echo_decay);
        self.echo_enabled.store(
            preset.echo_delay_ms > 1.0 && preset.echo_decay > 0.01,
            Ordering::Relaxed,
        );
    }

    pub fn snapshot_preset(&self) -> DspPreset {
        DspPreset {
            gain: self.gain.get(),
            noise_gate_threshold: if self.noise_gate_enabled.load(Ordering::Relaxed) {
                self.noise_gate_threshold.get()
            } else {
                0.0
            },
            pitch_shift: if self.pitch_enabled.load(Ordering::Relaxed) {
                self.pitch_shift.get()
            } else {
                1.0
            },
            formant_shift: if self.pitch_enabled.load(Ordering::Relaxed) {
                self.formant_shift.get()
            } else {
                1.0
            },
            echo_delay_ms: if self.echo_enabled.load(Ordering::Relaxed) {
                self.echo_delay_ms.get()
            } else {
                0.0
            },
            echo_decay: if self.echo_enabled.load(Ordering::Relaxed) {
                self.echo_decay.get()
            } else {
                0.0
            },
        }
    }
}

/// 실제 `cpal` 입출력 스트림을 보유하는 실시간 오디오 세션.
struct CpalAudioSession {
    _input_stream: Stream,
    _output_stream: Stream,
    summary: String,
}

impl AudioSession for CpalAudioSession {
    fn status_summary(&self) -> String {
        self.summary.clone()
    }
}

/// 선택된 실제 OS 마이크/스피커 장치로 `cpal` + `rtrb` 실시간 오디오 세션을 시작합니다.
pub fn start_cpal_session(
    input_device: Device,
    output_device: Device,
    shared: Arc<SharedDspParams>,
) -> Result<Box<dyn AudioSession>> {
    let input_config: StreamConfig = input_device
        .default_input_config()
        .context("입력 장치 기본 설정 조회 실패")?
        .into();
    let output_config: StreamConfig = output_device
        .default_output_config()
        .context("출력 장치 기본 설정 조회 실패")?
        .into();

    let in_channels = input_config.channels as usize;
    let out_channels = output_config.channels as usize;
    let sample_rate = output_config.sample_rate;

    let (mut producer, mut consumer) = RingBuffer::<f32>::new(8192);

    // 스트림 시작 전 DSP 버퍼 사전 할당 (Layer 1 힙 할당 금지 준수)
    let delay_ms = shared.echo_delay_ms.get().clamp(10.0, 1000.0);
    let delay_samples = ((sample_rate as f32) * (delay_ms / 1000.0)) as usize;
    let decay = shared.echo_decay.get().clamp(0.0, 0.9);

    let mut echo = Echo::new(delay_samples, decay);
    let mut gain = Gain::new(shared.gain.get());

    let shared_in = Arc::clone(&shared);
    let input_stream = input_device.build_input_stream(
        input_config,
        move |data: &[f32], _| {
            let mut peak = 0.0_f32;
            for frame in data.chunks_exact(in_channels) {
                let sum: f32 = frame.iter().sum();
                let mono = sum / (in_channels as f32);
                peak = peak.max(mono.abs());
                let _ = producer.push(mono);
            }
            shared_in.input_peak.set(peak.min(1.0));
        },
        |_err| {},
        None,
    )?;

    let shared_out = Arc::clone(&shared);
    let output_stream = output_device.build_output_stream(
        output_config,
        move |data: &mut [f32], _| {
            let bypass = shared_out.bypass_all.load(Ordering::Relaxed);
            let echo_on = shared_out.echo_enabled.load(Ordering::Relaxed);
            let gate_on = shared_out.noise_gate_enabled.load(Ordering::Relaxed);
            let gate_thresh = shared_out.noise_gate_threshold.get();
            gain.set_factor(shared_out.gain.get());

            let mut peak = 0.0_f32;
            for frame in data.chunks_exact_mut(out_channels) {
                let sample = consumer.pop().unwrap_or(0.0);
                let mut mono = [sample];

                if !bypass {
                    if gate_on && mono[0].abs() < gate_thresh {
                        mono[0] = 0.0;
                    }
                    if echo_on {
                        echo.process(&mut mono);
                    }
                    gain.process(&mut mono);
                }

                let clamped = mono[0].clamp(-1.0, 1.0);
                peak = peak.max(clamped.abs());
                frame.fill(clamped);
            }
            shared_out.output_peak.set(peak.min(1.0));
        },
        |_err| {},
        None,
    )?;

    input_stream.play()?;
    output_stream.play()?;

    let mismatch_note = if input_config.sample_rate != output_config.sample_rate {
        format!(
            " | ⚠️ 샘플레이트 불일치({}Hz→{}Hz)",
            input_config.sample_rate, output_config.sample_rate
        )
    } else {
        String::new()
    };

    let summary = format!(
        "실시간 실행 중 ({}Hz, {}ch → {}ch){}",
        sample_rate, in_channels, out_channels, mismatch_note
    );

    Ok(Box::new(CpalAudioSession {
        _input_stream: input_stream,
        _output_stream: output_stream,
        summary,
    }))
}

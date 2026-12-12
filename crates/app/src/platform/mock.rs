//! macOS 및 Windows 환경을 하드웨어 없이 시뮬레이션하는 Mock 오디오 어댑터.
//!
//! 실제 마이크나 Windows PC 없이도 UI 장치 선택, 가상 케이블 감지,
//! 실시간 VU 미터(Gain/Noise Gate/Echo/Rhythm 반영), CLI 경로 차이를 검증할 수 있습니다.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::Result;

use crate::audio_engine::{AudioSession, SharedDspParams};
use crate::platform::{AudioDeviceInfo, PlatformAudioAdapter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockOsProfile {
    MacOs,
    Windows,
}

pub struct MockAudioAdapter {
    profile: MockOsProfile,
}

impl MockAudioAdapter {
    pub fn new(profile: MockOsProfile) -> Self {
        Self { profile }
    }
}

impl PlatformAudioAdapter for MockAudioAdapter {
    fn platform_name(&self) -> &'static str {
        match self.profile {
            MockOsProfile::MacOs => "Mock macOS (CoreAudio 시뮬레이션)",
            MockOsProfile::Windows => "Mock Windows (WASAPI 시뮬레이션)",
        }
    }

    fn recommended_virtual_cable(&self) -> &'static str {
        match self.profile {
            MockOsProfile::MacOs => "BlackHole 2ch",
            MockOsProfile::Windows => "CABLE Input (VB-Audio Virtual Cable)",
        }
    }

    fn list_input_devices(&self) -> Vec<AudioDeviceInfo> {
        match self.profile {
            MockOsProfile::MacOs => vec![
                AudioDeviceInfo {
                    name: "MacBook Pro Microphone".to_string(),
                    sample_rate: 48_000,
                    channels: 1,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "AirPods Pro Hands-Free".to_string(),
                    sample_rate: 24_000,
                    channels: 1,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "BlackHole 2ch".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: true,
                },
            ],
            MockOsProfile::Windows => vec![
                AudioDeviceInfo {
                    name: "Microphone (Realtek(R) Audio)".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "Shure MV7 USB Microphone".to_string(),
                    sample_rate: 44_100,
                    channels: 1,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "CABLE Output (VB-Audio Virtual Cable)".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: true,
                },
            ],
        }
    }

    fn list_output_devices(&self) -> Vec<AudioDeviceInfo> {
        match self.profile {
            MockOsProfile::MacOs => vec![
                AudioDeviceInfo {
                    name: "MacBook Pro Speakers".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "External Headphones".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "BlackHole 2ch".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: true,
                },
            ],
            MockOsProfile::Windows => vec![
                AudioDeviceInfo {
                    name: "Speakers (Realtek(R) Audio)".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "Headphones (HyperX Cloud II)".to_string(),
                    sample_rate: 44_100,
                    channels: 2,
                    is_virtual_cable: false,
                },
                AudioDeviceInfo {
                    name: "CABLE Input (VB-Audio Virtual Cable)".to_string(),
                    sample_rate: 48_000,
                    channels: 2,
                    is_virtual_cable: true,
                },
            ],
        }
    }

    fn default_input_name(&self) -> Option<String> {
        self.list_input_devices().first().map(|d| d.name.clone())
    }

    fn default_output_name(&self) -> Option<String> {
        self.list_output_devices().last().map(|d| d.name.clone())
    }

    fn external_cli_path(&self, tool_name: &str) -> PathBuf {
        match self.profile {
            MockOsProfile::MacOs => PathBuf::from("bin").join(tool_name),
            MockOsProfile::Windows => PathBuf::from("bin").join(format!("{tool_name}.exe")),
        }
    }

    fn start_session(
        &self,
        input_name: &str,
        output_name: &str,
        shared: Arc<SharedDspParams>,
    ) -> Result<Box<dyn AudioSession>> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop_flag);
        let shared_for_thread = Arc::clone(&shared);

        // 가짜 마이크 음성 파형(말하는 리듬)을 시뮬레이션해 VU 미터가 슬라이더에 반응하도록 함
        let handle = thread::spawn(move || {
            let mut t = 0.0_f32;
            let mut echo_tail = 0.0_f32;

            while !stop_for_thread.load(Ordering::Relaxed) {
                t += 0.05;
                // 자연스럽게 말하다 쉬는 가짜 음성 입력 신호 (0.0 ~ 0.72)
                let speech_burst = ((t * 0.9).sin().max(0.0)) * (0.35 + 0.35 * (t * 3.7).sin().abs());
                let ambient_noise = 0.03 * (t * 11.0).sin().abs();
                let raw_in = (speech_burst + ambient_noise).clamp(0.0, 1.0);
                shared_for_thread.input_peak.set(raw_in);

                let bypass = shared_for_thread.bypass_all.load(Ordering::Relaxed);
                let out_level = if bypass {
                    raw_in
                } else {
                    let mut v = raw_in;
                    if shared_for_thread.noise_gate_enabled.load(Ordering::Relaxed)
                        && v < shared_for_thread.noise_gate_threshold.get()
                    {
                        v = 0.0;
                    }
                    if shared_for_thread.echo_enabled.load(Ordering::Relaxed) {
                        let decay = shared_for_thread.echo_decay.get().clamp(0.0, 0.9);
                        echo_tail = (echo_tail * decay + v * 0.5).clamp(0.0, 1.0);
                        v = (v + echo_tail * decay).clamp(0.0, 1.0);
                    } else {
                        echo_tail = 0.0;
                    }
                    if shared_for_thread.rhythm_enabled.load(Ordering::Relaxed) {
                        let bpm = shared_for_thread.rhythm_bpm.get().max(40.0);
                        let depth = shared_for_thread.rhythm_depth.get().clamp(0.0, 1.0);
                        let lfo = 0.5 + 0.5 * (t * (bpm / 60.0) * 1.5).sin();
                        v *= 1.0 - depth * (1.0 - lfo);
                    }
                    (v * shared_for_thread.gain.get()).clamp(0.0, 1.0)
                };

                shared_for_thread.output_peak.set(out_level);
                thread::sleep(Duration::from_millis(33));
            }

            shared_for_thread.input_peak.set(0.0);
            shared_for_thread.output_peak.set(0.0);
        });

        let summary = format!(
            "Mock 시뮬레이션 중 [{} → {}]",
            input_name, output_name
        );

        Ok(Box::new(MockAudioSession {
            stop_flag,
            handle: Some(handle),
            summary,
        }))
    }
}

struct MockAudioSession {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    summary: String,
}

impl AudioSession for MockAudioSession {
    fn status_summary(&self) -> String {
        self.summary.clone()
    }
}

impl Drop for MockAudioSession {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

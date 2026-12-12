//! `egui` 기반 Mimicub 테스트용 GUI.
//!
//! - 상단: OS 어댑터 전환 (`실제 OS` / `Mock: macOS` / `Mock: Windows`), 실행/중지, 바이패스
//! - 중단 좌측: 입·출력 장치 선택(가상 케이블 강조), 실시간 VU 레벨 미터, CLI 경로 확인
//! - 중단 우측: DSP 이펙터 랙 (Gain, Noise Gate, Echo, Pitch/Formant, Rhythm)
//! - 하단: 원클릭 `DspPreset` 및 Mock Voice Matcher 시뮬레이션

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use core_dsp::preset::DspPreset;
use eframe::egui;

use crate::audio_engine::{AudioSession, SharedDspParams};
use crate::logo::draw_tiger_logo;
use crate::platform::{AdapterMode, AudioDeviceInfo, PlatformAudioAdapter, create_adapter};
use crate::presets::{CustomPreset, PresetStore};

struct NamedPreset {
    name: &'static str,
    description: &'static str,
    preset: DspPreset,
}

struct MockVoiceTarget {
    name: &'static str,
    similarity_pct: u8,
    preset: DspPreset,
}

const BUILTIN_PRESETS: &[NamedPreset] = &[
    NamedPreset {
        name: "원본 (Clean)",
        description: "변조 없음",
        preset: DspPreset {
            gain: 1.0,
            noise_gate_threshold: 0.0,
            pitch_shift: 1.0,
            formant_shift: 1.0,
            echo_delay_ms: 0.0,
            echo_decay: 0.0,
        },
    },
    NamedPreset {
        name: "동굴 에코",
        description: "350ms 메아리",
        preset: DspPreset {
            gain: 1.0,
            noise_gate_threshold: 0.02,
            pitch_shift: 1.0,
            formant_shift: 1.0,
            echo_delay_ms: 350.0,
            echo_decay: 0.48,
        },
    },
    NamedPreset {
        name: "하이톤 캐릭터",
        description: "피치/포먼트 업",
        preset: DspPreset {
            gain: 1.05,
            noise_gate_threshold: 0.03,
            pitch_shift: 1.35,
            formant_shift: 1.20,
            echo_delay_ms: 120.0,
            echo_decay: 0.20,
        },
    },
    NamedPreset {
        name: "저음 나레이션",
        description: "묵직한 보이스",
        preset: DspPreset {
            gain: 1.15,
            noise_gate_threshold: 0.04,
            pitch_shift: 0.78,
            formant_shift: 0.85,
            echo_delay_ms: 180.0,
            echo_decay: 0.18,
        },
    },
];

const MOCK_TARGETS: &[MockVoiceTarget] = &[
    MockVoiceTarget {
        name: "타겟 A — 저음 라디오 DJ",
        similarity_pct: 84,
        preset: DspPreset {
            gain: 1.10,
            noise_gate_threshold: 0.03,
            pitch_shift: 0.82,
            formant_shift: 0.88,
            echo_delay_ms: 140.0,
            echo_decay: 0.15,
        },
    },
    MockVoiceTarget {
        name: "타겟 B — 밝은 애니메이션 캐릭터",
        similarity_pct: 79,
        preset: DspPreset {
            gain: 1.05,
            noise_gate_threshold: 0.02,
            pitch_shift: 1.32,
            formant_shift: 1.18,
            echo_delay_ms: 90.0,
            echo_decay: 0.12,
        },
    },
    MockVoiceTarget {
        name: "타겟 C — 몽환적 동굴 보컬",
        similarity_pct: 91,
        preset: DspPreset {
            gain: 1.0,
            noise_gate_threshold: 0.02,
            pitch_shift: 1.05,
            formant_shift: 1.0,
            echo_delay_ms: 420.0,
            echo_decay: 0.55,
        },
    },
];

pub struct MimicubApp {
    adapter_mode: AdapterMode,
    adapter: Box<dyn PlatformAudioAdapter>,
    input_devices: Vec<AudioDeviceInfo>,
    output_devices: Vec<AudioDeviceInfo>,
    selected_input: String,
    selected_output: String,

    shared: Arc<SharedDspParams>,
    session: Option<Box<dyn AudioSession>>,
    status_message: String,

    selected_mock_target: usize,
    matcher_log: String,

    preset_store: PresetStore,
    new_preset_name: String,
}

impl MimicubApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let initial_mode = AdapterMode::MockMacOs;
        let adapter = create_adapter(initial_mode);
        let shared = Arc::new(SharedDspParams::default());

        let mut app = Self {
            adapter_mode: initial_mode,
            adapter,
            input_devices: Vec::new(),
            output_devices: Vec::new(),
            selected_input: String::new(),
            selected_output: String::new(),
            shared,
            session: None,
            status_message: "대기 중 — 상단의 [오디오 시작]을 눌러 테스트하세요.".to_string(),
            selected_mock_target: 0,
            matcher_log: "타겟 목소리를 선택한 뒤 [비교 매칭 (Mock)]을 눌러 프리셋을 계산해 보세요."
                .to_string(),
            preset_store: PresetStore::load_default(),
            new_preset_name: String::new(),
        };
        app.refresh_devices();
        app
    }

    fn apply_custom_preset(&self, item: &CustomPreset) {
        self.shared.apply_preset(&item.preset);
        self.shared
            .rhythm_enabled
            .store(item.rhythm_enabled, Ordering::Relaxed);
        self.shared.rhythm_bpm.set(item.rhythm_bpm);
        self.shared.rhythm_depth.set(item.rhythm_depth);
    }

    fn capture_custom_preset(&self, name: String) -> CustomPreset {
        CustomPreset {
            name,
            preset: self.shared.snapshot_preset(),
            rhythm_enabled: self.shared.rhythm_enabled.load(Ordering::Relaxed),
            rhythm_bpm: self.shared.rhythm_bpm.get(),
            rhythm_depth: self.shared.rhythm_depth.get(),
        }
    }

    fn switch_adapter(&mut self, new_mode: AdapterMode) {
        if self.adapter_mode == new_mode {
            return;
        }
        self.stop_audio();
        self.adapter_mode = new_mode;
        self.adapter = create_adapter(new_mode);
        self.refresh_devices();
        self.status_message = format!("어댑터 전환됨: {}", self.adapter.platform_name());
    }

    fn refresh_devices(&mut self) {
        self.input_devices = self.adapter.list_input_devices();
        self.output_devices = self.adapter.list_output_devices();

        self.selected_input = self
            .adapter
            .default_input_name()
            .or_else(|| self.input_devices.first().map(|d| d.name.clone()))
            .unwrap_or_default();

        self.selected_output = self
            .adapter
            .default_output_name()
            .or_else(|| self.output_devices.first().map(|d| d.name.clone()))
            .unwrap_or_default();
    }

    fn start_audio(&mut self) {
        self.stop_audio();
        match self.adapter.start_session(
            &self.selected_input,
            &self.selected_output,
            Arc::clone(&self.shared),
        ) {
            Ok(session) => {
                self.status_message = session.status_summary();
                self.session = Some(session);
            }
            Err(err) => {
                self.status_message = format!("❌ 시작 실패: {err:#}");
            }
        }
    }

    fn stop_audio(&mut self) {
        if self.session.take().is_some() {
            self.shared.input_peak.set(0.0);
            self.shared.output_peak.set(0.0);
            self.status_message = "중지됨".to_string();
        }
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                draw_tiger_logo(ui, 36.0)
                    .on_hover_text("Mimicub 장산범(은빛 백호) 로고 — assets/mimicub-logo.svg");
                ui.vertical(|ui| {
                    ui.heading(
                        egui::RichText::new("Mimicub")
                            .strong()
                            .color(egui::Color32::from_rgb(226, 232, 240)),
                    );
                    ui.label(
                        egui::RichText::new("Real-Time Voice Changer")
                            .weak()
                            .small(),
                    );
                });
                ui.separator();

                ui.label("OS 어댑터:");
                let mut next_mode = self.adapter_mode;
                egui::ComboBox::from_id_salt("adapter_mode_combo")
                    .selected_text(self.adapter_mode.label())
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for mode in [
                            AdapterMode::NativeOs,
                            AdapterMode::MockMacOs,
                            AdapterMode::MockWindows,
                        ] {
                            ui.selectable_value(&mut next_mode, mode, mode.label());
                        }
                    });
                if next_mode != self.adapter_mode {
                    self.switch_adapter(next_mode);
                }

                ui.separator();

                if self.session.is_some() {
                    if ui
                        .add(
                            egui::Button::new("⏹ 오디오 중지")
                                .fill(egui::Color32::from_rgb(150, 48, 48)),
                        )
                        .clicked()
                    {
                        self.stop_audio();
                    }
                } else if ui
                    .add(
                        egui::Button::new("▶ 오디오 시작")
                            .fill(egui::Color32::from_rgb(38, 128, 72)),
                    )
                    .clicked()
                {
                    self.start_audio();
                }

                let mut bypass = self.shared.bypass_all.load(Ordering::Relaxed);
                if ui.toggle_value(&mut bypass, "🔇 전체 바이패스").changed() {
                    self.shared.bypass_all.store(bypass, Ordering::Relaxed);
                }
            });
            ui.add_space(4.0);
        });
    }

    fn render_io_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style())
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("오디오 I/O & 어댑터 정보");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("🔄 장치 새로고침").clicked() {
                            self.refresh_devices();
                        }
                    });
                });
                ui.separator();

                ui.label(format!("활성 어댑터: {}", self.adapter.platform_name()));
                ui.label(
                    egui::RichText::new(format!(
                        "권장 가상 마이크: {}",
                        self.adapter.recommended_virtual_cable()
                    ))
                    .small()
                    .weak(),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "외부 CLI 경로: {}",
                        self.adapter.external_cli_path("voice-analyzer").display()
                    ))
                    .small()
                    .weak(),
                );
                ui.add_space(8.0);

                ui.label("입력 장치 (마이크)");
                egui::ComboBox::from_id_salt("input_device_combo")
                    .selected_text(if self.selected_input.is_empty() {
                        "장치 없음"
                    } else {
                        &self.selected_input
                    })
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for dev in &self.input_devices {
                            ui.selectable_value(
                                &mut self.selected_input,
                                dev.name.clone(),
                                dev.display_label(),
                            );
                        }
                    });

                ui.add_space(6.0);
                ui.label("출력 장치 (스피커 / 가상 케이블)");
                egui::ComboBox::from_id_salt("output_device_combo")
                    .selected_text(if self.selected_output.is_empty() {
                        "장치 없음"
                    } else {
                        &self.selected_output
                    })
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for dev in &self.output_devices {
                            ui.selectable_value(
                                &mut self.selected_output,
                                dev.name.clone(),
                                dev.display_label(),
                            );
                        }
                    });

                // 선택된 입출력 장치 간 샘플레이트 불일치 사전 경고
                let in_sr = self
                    .input_devices
                    .iter()
                    .find(|d| d.name == self.selected_input)
                    .map(|d| d.sample_rate);
                let out_sr = self
                    .output_devices
                    .iter()
                    .find(|d| d.name == self.selected_output)
                    .map(|d| d.sample_rate);
                if let (Some(i), Some(o)) = (in_sr, out_sr)
                    && i != o
                {
                    ui.add_space(4.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(240, 180, 60),
                        format!("⚠ 샘플레이트 불일치: 입력 {i}Hz / 출력 {o}Hz (리샘플링 필요)"),
                    );
                }

                ui.add_space(10.0);
                ui.strong("실시간 레벨 미터 (Lock-free AtomicF32)");
                let in_peak = self.shared.input_peak.get();
                let out_peak = self.shared.output_peak.get();

                ui.horizontal(|ui| {
                    ui.label("IN ");
                    ui.add(
                        egui::ProgressBar::new(in_peak)
                            .text(format!("{:.0}%", in_peak * 100.0))
                            .fill(egui::Color32::from_rgb(65, 165, 235)),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("OUT");
                    ui.add(
                        egui::ProgressBar::new(out_peak)
                            .text(format!("{:.0}%", out_peak * 100.0))
                            .fill(if out_peak > 0.85 {
                                egui::Color32::from_rgb(220, 75, 75)
                            } else {
                                egui::Color32::from_rgb(65, 190, 115)
                            }),
                    );
                });

                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.status_message).small());
            });
    }

    fn render_dsp_rack(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style())
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.strong("DSP 이펙터 랙 (파이프라인 순서)");
                ui.label(
                    egui::RichText::new("Noise Gate → Pitch/Formant → Echo → Rhythm → Master Gain")
                        .small()
                        .weak(),
                );
                ui.separator();

                // 1. Noise Gate
                let mut gate_on = self.shared.noise_gate_enabled.load(Ordering::Relaxed);
                let mut gate_thresh = self.shared.noise_gate_threshold.get();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut gate_on, "1. Noise Gate").changed() {
                        self.shared
                            .noise_gate_enabled
                            .store(gate_on, Ordering::Relaxed);
                    }
                    ui.label(egui::RichText::new("[실시간 동작]").small().weak());
                });
                ui.add_enabled_ui(gate_on, |ui| {
                    if ui
                        .add(
                            egui::Slider::new(&mut gate_thresh, 0.0..=0.30)
                                .text("Threshold (잡음 컷)"),
                        )
                        .changed()
                    {
                        self.shared.noise_gate_threshold.set(gate_thresh);
                    }
                });
                ui.add_space(6.0);

                // 2. Pitch & Formant
                let mut pitch_on = self.shared.pitch_enabled.load(Ordering::Relaxed);
                let mut pitch = self.shared.pitch_shift.get();
                let mut formant = self.shared.formant_shift.get();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut pitch_on, "2. Pitch / Formant").changed() {
                        self.shared
                            .pitch_enabled
                            .store(pitch_on, Ordering::Relaxed);
                    }
                    ui.label(
                        egui::RichText::new("[Step 4 DSP 연동 예정]")
                            .small()
                            .color(egui::Color32::from_rgb(200, 170, 90)),
                    );
                });
                ui.add_enabled_ui(pitch_on, |ui| {
                    if ui
                        .add(egui::Slider::new(&mut pitch, 0.5..=2.0).text("Pitch 배율"))
                        .changed()
                    {
                        self.shared.pitch_shift.set(pitch);
                    }
                    if ui
                        .add(egui::Slider::new(&mut formant, 0.5..=2.0).text("Formant 음색"))
                        .changed()
                    {
                        self.shared.formant_shift.set(formant);
                    }
                });
                ui.add_space(6.0);

                // 3. Echo
                let mut echo_on = self.shared.echo_enabled.load(Ordering::Relaxed);
                let mut delay_ms = self.shared.echo_delay_ms.get();
                let mut decay = self.shared.echo_decay.get();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut echo_on, "3. Echo (메아리)").changed() {
                        self.shared
                            .echo_enabled
                            .store(echo_on, Ordering::Relaxed);
                    }
                    ui.label(egui::RichText::new("[실시간 동작]").small().weak());
                });
                ui.add_enabled_ui(echo_on, |ui| {
                    if ui
                        .add(
                            egui::Slider::new(&mut delay_ms, 20.0..=800.0)
                                .suffix(" ms")
                                .text("Delay (재시작 시 반영)"),
                        )
                        .changed()
                    {
                        self.shared.echo_delay_ms.set(delay_ms);
                    }
                    if ui
                        .add(egui::Slider::new(&mut decay, 0.0..=0.85).text("Decay (감쇠율)"))
                        .changed()
                    {
                        self.shared.echo_decay.set(decay);
                    }
                });
                ui.add_space(6.0);

                // 4. Rhythm Gate
                let mut rhythm_on = self.shared.rhythm_enabled.load(Ordering::Relaxed);
                let mut bpm = self.shared.rhythm_bpm.get();
                let mut depth = self.shared.rhythm_depth.get();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut rhythm_on, "4. Rhythm Gate").changed() {
                        self.shared
                            .rhythm_enabled
                            .store(rhythm_on, Ordering::Relaxed);
                    }
                    ui.label(
                        egui::RichText::new("[Mock 반영 / Step 4 연동 예정]")
                            .small()
                            .color(egui::Color32::from_rgb(200, 170, 90)),
                    );
                });
                ui.add_enabled_ui(rhythm_on, |ui| {
                    if ui
                        .add(egui::Slider::new(&mut bpm, 60.0..=200.0).text("BPM"))
                        .changed()
                    {
                        self.shared.rhythm_bpm.set(bpm);
                    }
                    if ui
                        .add(egui::Slider::new(&mut depth, 0.0..=1.0).text("Depth"))
                        .changed()
                    {
                        self.shared.rhythm_depth.set(depth);
                    }
                });
                ui.add_space(6.0);

                // 5. Master Gain
                ui.separator();
                let mut gain = self.shared.gain.get();
                if ui
                    .add(egui::Slider::new(&mut gain, 0.0..=2.0).text("5. Master Gain (볼륨)"))
                    .changed()
                {
                    self.shared.gain.set(gain);
                }
            });
    }

    fn render_presets_and_matcher(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style())
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.strong("프리셋 & Voice Matcher (Mock 테스트)");
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label("기본 프리셋:");
                    for item in BUILTIN_PRESETS {
                        if ui
                            .button(item.name)
                            .on_hover_text(item.description)
                            .clicked()
                        {
                            self.shared.apply_preset(&item.preset);
                            self.status_message = format!("기본 프리셋 적용됨: {}", item.name);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("커스텀 프리셋 저장:");
                    let input_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.new_preset_name)
                            .desired_width(180.0)
                            .hint_text("이름 입력 (예: 내 방송용)"),
                    );
                    let enter_pressed =
                        input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    if ui.button("💾 현재 설정 저장").clicked() || enter_pressed {
                        let name = self.new_preset_name.trim().to_string();
                        if name.is_empty() {
                            self.status_message = "⚠ 저장할 프리셋 이름을 입력해 주세요.".to_string();
                        } else {
                            let item = self.capture_custom_preset(name.clone());
                            match self.preset_store.upsert(item) {
                                Ok(()) => {
                                    self.new_preset_name.clear();
                                    self.status_message =
                                        format!("💾 커스텀 프리셋 '{}' 저장 완료", name);
                                }
                                Err(err) => {
                                    self.status_message = format!("❌ 프리셋 저장 실패: {err:#}");
                                }
                            }
                        }
                    }
                });

                // 저장된 커스텀 프리셋 목록 (클릭 시 즉시 적용 / × 삭제)
                let saved_list: Vec<CustomPreset> = self.preset_store.presets().to_vec();
                let mut delete_target: Option<String> = None;
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("내 프리셋:");
                    if saved_list.is_empty() {
                        ui.label(
                            egui::RichText::new("아직 저장된 커스텀 프리셋이 없습니다.")
                                .small()
                                .weak(),
                        );
                    } else {
                        for item in &saved_list {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .button(&item.name)
                                        .on_hover_text(format!(
                                            "gain:{:.2} pitch:{:.2} echo:{:.0}ms/{:.2}",
                                            item.preset.gain,
                                            item.preset.pitch_shift,
                                            item.preset.echo_delay_ms,
                                            item.preset.echo_decay
                                        ))
                                        .clicked()
                                    {
                                        self.apply_custom_preset(item);
                                        self.status_message =
                                            format!("커스텀 프리셋 적용됨: {}", item.name);
                                    }
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("커스텀 프리셋 삭제")
                                        .clicked()
                                    {
                                        delete_target = Some(item.name.clone());
                                    }
                                });
                            });
                        }
                    }
                });
                if let Some(name) = delete_target {
                    match self.preset_store.remove(&name) {
                        Ok(()) => {
                            self.status_message = format!("🗑 커스텀 프리셋 '{}' 삭제됨", name);
                        }
                        Err(err) => {
                            self.status_message = format!("❌ 프리셋 삭제 실패: {err:#}");
                        }
                    }
                }
                ui.label(
                    egui::RichText::new(format!(
                        "저장 파일: {}",
                        self.preset_store.file_path().display()
                    ))
                    .small()
                    .weak(),
                );

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("타겟 목소리:");
                    egui::ComboBox::from_id_salt("mock_target_combo")
                        .selected_text(MOCK_TARGETS[self.selected_mock_target].name)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for (idx, target) in MOCK_TARGETS.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.selected_mock_target,
                                    idx,
                                    target.name,
                                );
                            }
                        });

                    if ui.button("🔍 비교 매칭 실행 (Mock)").clicked() {
                        let target = &MOCK_TARGETS[self.selected_mock_target];
                        let cli = self.adapter.external_cli_path("voice-analyzer");
                        self.shared.apply_preset(&target.preset);
                        self.matcher_log = format!(
                            "Mock 완료 ({}) → '{}' 유사도 {}% | Pitch {:.2}x, Formant {:.2}x, Echo {:.0}ms 적용",
                            cli.display(),
                            target.name,
                            target.similarity_pct,
                            target.preset.pitch_shift,
                            target.preset.formant_shift,
                            target.preset.echo_delay_ms
                        );
                    }
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new(&self.matcher_log).small().weak());

                let snap = self.shared.snapshot_preset();
                ui.label(
                    egui::RichText::new(format!(
                        "현재 DspPreset 스냅샷 → gain:{:.2}, gate:{:.2}, pitch:{:.2}, formant:{:.2}, echo:{:.0}ms/{:.2}",
                        snap.gain,
                        snap.noise_gate_threshold,
                        snap.pitch_shift,
                        snap.formant_shift,
                        snap.echo_delay_ms,
                        snap.echo_decay
                    ))
                    .small()
                    .monospace()
                    .weak(),
                );
            });
    }
}

impl eframe::App for MimicubApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_top_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.columns(2, |columns| {
                    self.render_io_panel(&mut columns[0]);
                    self.render_dsp_rack(&mut columns[1]);
                });
                ui.add_space(10.0);
                self.render_presets_and_matcher(ui);
            });
        });

        // 실행 중일 때만 약 30fps로 레벨 미터 갱신 (대기 중엔 CPU 점유 ~0% 유지!)
        if self.session.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
}

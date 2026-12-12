//! OS별 오디오 장치 어댑터 패턴 (`macOS` / `Windows` / `Mock`).
//!
//! UI 레이어는 구체 OS 구현을 알 필요 없이 `PlatformAudioAdapter` 트레이트만 통해
//! 장치 열거, 가상 마이크 감지, 외부 CLI 경로 해석, 오디오 세션 시작을 수행합니다.

#[cfg(target_os = "macos")]
pub mod macos;
pub mod mock;
#[cfg(target_os = "windows")]
pub mod windows;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;

use crate::audio_engine::{AudioSession, SharedDspParams};

/// UI 드롭다운 및 상태 표시용 오디오 장치 메타데이터
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    /// 가상 오디오 케이블(`BlackHole 2ch`, `VB-Cable` 등) 여부
    pub is_virtual_cable: bool,
}

impl AudioDeviceInfo {
    pub fn display_label(&self) -> String {
        let badge = if self.is_virtual_cable {
            " [가상케이블]"
        } else {
            ""
        };
        format!(
            "{}{} ({}Hz, {}ch)",
            self.name, badge, self.sample_rate, self.channels
        )
    }
}

/// UI에서 선택 가능한 어댑터 모드
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterMode {
    /// 현재 실행 중인 실제 OS 어댑터 (macOS CoreAudio 또는 Windows WASAPI)
    NativeOs,
    /// macOS 환경 시뮬레이션 Mock 어댑터 (BlackHole 2ch 포함)
    MockMacOs,
    /// Windows 환경 시뮬레이션 Mock 어댑터 (VB-Cable / WASAPI 포함)
    MockWindows,
}

impl AdapterMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::NativeOs => {
                #[cfg(target_os = "macos")]
                {
                    "실제 OS (macOS CoreAudio)"
                }
                #[cfg(target_os = "windows")]
                {
                    "실제 OS (Windows WASAPI)"
                }
                #[cfg(not(any(target_os = "macos", target_os = "windows")))]
                {
                    "실제 OS (Native)"
                }
            }
            Self::MockMacOs => "Mock: macOS (BlackHole 테스트)",
            Self::MockWindows => "Mock: Windows (VB-Cable 테스트)",
        }
    }
}

/// macOS, Windows, Mock 구현체가 공통으로 따르는 OS 어댑터 인터페이스
pub trait PlatformAudioAdapter {
    fn platform_name(&self) -> &'static str;
    fn recommended_virtual_cable(&self) -> &'static str;
    fn list_input_devices(&self) -> Vec<AudioDeviceInfo>;
    fn list_output_devices(&self) -> Vec<AudioDeviceInfo>;
    fn default_input_name(&self) -> Option<String>;
    fn default_output_name(&self) -> Option<String>;
    fn external_cli_path(&self, tool_name: &str) -> PathBuf;
    fn start_session(
        &self,
        input_name: &str,
        output_name: &str,
        shared: Arc<SharedDspParams>,
    ) -> Result<Box<dyn AudioSession>>;
}

/// 선택된 `AdapterMode`에 맞는 어댑터 인스턴스를 생성합니다.
pub fn create_adapter(mode: AdapterMode) -> Box<dyn PlatformAudioAdapter> {
    match mode {
        AdapterMode::NativeOs => {
            #[cfg(target_os = "macos")]
            {
                Box::new(macos::MacOsAudioAdapter)
            }
            #[cfg(target_os = "windows")]
            {
                Box::new(windows::WindowsAudioAdapter)
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                Box::new(mock::MockAudioAdapter::new(mock::MockOsProfile::MacOs))
            }
        }
        AdapterMode::MockMacOs => Box::new(mock::MockAudioAdapter::new(mock::MockOsProfile::MacOs)),
        AdapterMode::MockWindows => {
            Box::new(mock::MockAudioAdapter::new(mock::MockOsProfile::Windows))
        }
    }
}

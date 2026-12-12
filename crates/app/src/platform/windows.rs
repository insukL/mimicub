//! Windows(WASAPI) 전용 오디오 어댑터 구현.
//!
//! `VB-Cable (CABLE Input / CABLE Output)` 감지 및 `.exe` 외부 CLI 경로 해석을 담당합니다.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::Device;

use crate::audio_engine::{AudioSession, SharedDspParams, start_cpal_session};
use crate::platform::{AudioDeviceInfo, PlatformAudioAdapter};

pub struct WindowsAudioAdapter;

impl PlatformAudioAdapter for WindowsAudioAdapter {
    fn platform_name(&self) -> &'static str {
        "Windows (WASAPI)"
    }

    fn recommended_virtual_cable(&self) -> &'static str {
        "CABLE Input (VB-Audio Virtual Cable)"
    }

    fn list_input_devices(&self) -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let Ok(devices) = host.input_devices() else {
            return Vec::new();
        };

        devices
            .filter_map(|dev| {
                let name = extract_name(&dev);
                let cfg = dev.default_input_config().ok()?;
                Some(AudioDeviceInfo {
                    is_virtual_cable: is_windows_virtual_cable(&name),
                    name,
                    sample_rate: cfg.sample_rate(),
                    channels: cfg.channels(),
                })
            })
            .collect()
    }

    fn list_output_devices(&self) -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let Ok(devices) = host.output_devices() else {
            return Vec::new();
        };

        devices
            .filter_map(|dev| {
                let name = extract_name(&dev);
                let cfg = dev.default_output_config().ok()?;
                Some(AudioDeviceInfo {
                    is_virtual_cable: is_windows_virtual_cable(&name),
                    name,
                    sample_rate: cfg.sample_rate(),
                    channels: cfg.channels(),
                })
            })
            .collect()
    }

    fn default_input_name(&self) -> Option<String> {
        cpal::default_host()
            .default_input_device()
            .map(|d| extract_name(&d))
    }

    fn default_output_name(&self) -> Option<String> {
        cpal::default_host()
            .default_output_device()
            .map(|d| extract_name(&d))
    }

    fn external_cli_path(&self, tool_name: &str) -> PathBuf {
        PathBuf::from("bin").join(format!("{tool_name}.exe"))
    }

    fn start_session(
        &self,
        input_name: &str,
        output_name: &str,
        shared: Arc<SharedDspParams>,
    ) -> Result<Box<dyn AudioSession>> {
        let host = cpal::default_host();

        let input_device = host
            .input_devices()?
            .find(|d| extract_name(d) == input_name)
            .or_else(|| host.default_input_device())
            .context("선택한 Windows 입력 장치를 찾을 수 없습니다")?;

        let output_device = host
            .output_devices()?
            .find(|d| extract_name(d) == output_name)
            .or_else(|| host.default_output_device())
            .context("선택한 Windows 출력 장치를 찾을 수 없습니다")?;

        start_cpal_session(input_device, output_device, shared)
    }
}

fn extract_name(device: &Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "Unknown WASAPI Device".to_string())
}

fn is_windows_virtual_cable(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("vb-audio") || lower.contains("cable input") || lower.contains("voicemeeter")
}

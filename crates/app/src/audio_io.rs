//! OS별 기본 오디오 입출력 장치(`cpal`) 탐색 및 설정 보일러플레이트.
//!
//! macOS(CoreAudio)와 Windows(WASAPI)의 차이를 추상화하여
//! 기본 마이크/스피커 장치와 `StreamConfig`를 가져옵니다.

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, StreamConfig};

/// 기본 마이크와 스피커 장치 및 스트림 설정 묶음
pub struct AudioDevices {
    pub input_device: Device,
    pub input_config: StreamConfig,
    pub output_device: Device,
    pub output_config: StreamConfig,
}

/// 시스템 기본 마이크와 스피커를 찾아 설정 정보를 반환합니다.
pub fn open_default_devices() -> Result<AudioDevices> {
    let host = cpal::default_host();

    let input_device = host
        .default_input_device()
        .context("기본 마이크(입력 장치)를 찾을 수 없습니다")?;
    let output_device = host
        .default_output_device()
        .context("기본 스피커(출력 장치)를 찾을 수 없습니다")?;

    let input_config: StreamConfig = input_device
        .default_input_config()
        .context("마이크 기본 설정을 불러오지 못했습니다")?
        .into();
    let output_config: StreamConfig = output_device
        .default_output_config()
        .context("스피커 기본 설정을 불러오지 못했습니다")?
        .into();

    let in_name = device_name(&input_device);
    let out_name = device_name(&output_device);

    println!(
        "[입력 장치] {} ({}Hz, {}ch)",
        in_name, input_config.sample_rate, input_config.channels
    );
    println!(
        "[출력 장치] {} ({}Hz, {}ch)",
        out_name, output_config.sample_rate, output_config.channels
    );

    if input_config.sample_rate != output_config.sample_rate {
        println!(
            "⚠️ 주의: 입력({}Hz)과 출력({}Hz)의 샘플레이트가 다릅니다. (향후 리샘플링 단계에서 보정 예정)",
            input_config.sample_rate, output_config.sample_rate
        );
    }

    Ok(AudioDevices {
        input_device,
        input_config,
        output_device,
        output_config,
    })
}

fn device_name(device: &Device) -> String {
    device
        .description()
        .map(|desc| desc.name().to_string())
        .unwrap_or_else(|_| "알 수 없는 장치".to_string())
}

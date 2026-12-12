//! 사용자 커스텀 프리셋 저장/불러오기 관리 모듈.
//!
//! - macOS: `~/Library/Application Support/mimicub/custom_presets.cfg`
//! - Windows: `%APPDATA%\mimicub\custom_presets.cfg`
//!
//! 추가 의존성 없이 가볍고 사람이 읽을 수 있는 텍스트 포맷으로 영구 저장합니다.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use core_dsp::preset::DspPreset;

/// 사용자가 직접 저장한 커스텀 프리셋
#[derive(Debug, Clone, PartialEq)]
pub struct CustomPreset {
    pub name: String,
    pub preset: DspPreset,
    pub rhythm_enabled: bool,
    pub rhythm_bpm: f32,
    pub rhythm_depth: f32,
}

/// 디스크에 영구 저장되는 커스텀 프리셋 저장소
pub struct PresetStore {
    file_path: PathBuf,
    presets: Vec<CustomPreset>,
}

impl PresetStore {
    /// OS별 표준 설정 디렉토리에서 커스텀 프리셋을 로드합니다.
    pub fn load_default() -> Self {
        let file_path = default_store_path();
        Self::load_from_path(file_path)
    }

    pub fn load_from_path(file_path: PathBuf) -> Self {
        let presets = fs::read_to_string(&file_path)
            .map(|content| parse_presets(&content))
            .unwrap_or_default();

        Self { file_path, presets }
    }

    pub fn presets(&self) -> &[CustomPreset] {
        &self.presets
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    /// 같은 이름이 이미 있으면 덮어쓰고, 없으면 새로 추가한 뒤 디스크에 저장합니다.
    pub fn upsert(&mut self, item: CustomPreset) -> Result<()> {
        if let Some(existing) = self.presets.iter_mut().find(|p| p.name == item.name) {
            *existing = item;
        } else {
            self.presets.push(item);
        }
        self.persist()
    }

    /// 이름으로 커스텀 프리셋을 삭제하고 디스크에 반영합니다.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        self.presets.retain(|p| p.name != name);
        self.persist()
    }

    fn persist(&self) -> Result<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("프리셋 저장 폴더 생성 실패: {}", parent.display())
            })?;
        }
        let encoded = serialize_presets(&self.presets);
        fs::write(&self.file_path, encoded)
            .with_context(|| format!("프리셋 파일 저장 실패: {}", self.file_path.display()))?;
        Ok(())
    }
}

fn default_store_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata)
                .join("mimicub")
                .join("custom_presets.cfg");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("mimicub")
                .join("custom_presets.cfg");
        }
    }

    PathBuf::from("mimicub_custom_presets.cfg")
}

fn sanitize_name(name: &str) -> String {
    name.replace(['\t', '\r', '\n'], " ").trim().to_string()
}

fn serialize_presets(presets: &[CustomPreset]) -> String {
    let mut out = String::from("# Mimicub Custom Presets (v1)\n");
    for item in presets {
        let safe_name = sanitize_name(&item.name);
        if safe_name.is_empty() {
            continue;
        }
        let p = item.preset;
        out.push_str(&format!(
            "{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.2}\t{:.4}\t{}\t{:.2}\t{:.4}\n",
            safe_name,
            p.gain,
            p.noise_gate_threshold,
            p.pitch_shift,
            p.formant_shift,
            p.echo_delay_ms,
            p.echo_decay,
            if item.rhythm_enabled { 1 } else { 0 },
            item.rhythm_bpm,
            item.rhythm_depth
        ));
    }
    out
}

fn parse_presets(content: &str) -> Vec<CustomPreset> {
    content
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 10 {
                return None;
            }
            Some(CustomPreset {
                name: cols[0].trim().to_string(),
                preset: DspPreset {
                    gain: cols[1].parse().ok()?,
                    noise_gate_threshold: cols[2].parse().ok()?,
                    pitch_shift: cols[3].parse().ok()?,
                    formant_shift: cols[4].parse().ok()?,
                    echo_delay_ms: cols[5].parse().ok()?,
                    echo_decay: cols[6].parse().ok()?,
                },
                rhythm_enabled: cols[7].trim() == "1",
                rhythm_bpm: cols[8].parse().ok()?,
                rhythm_depth: cols[9].parse().ok()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_presets_roundtrip_serialize_and_parse() {
        let original = vec![CustomPreset {
            name: "내 동굴 목소리".to_string(),
            preset: DspPreset {
                gain: 1.25,
                noise_gate_threshold: 0.03,
                pitch_shift: 0.85,
                formant_shift: 0.90,
                echo_delay_ms: 320.0,
                echo_decay: 0.52,
            },
            rhythm_enabled: true,
            rhythm_bpm: 128.0,
            rhythm_depth: 0.4,
        }];

        let encoded = serialize_presets(&original);
        let decoded = parse_presets(&encoded);

        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].name, "내 동굴 목소리");
        assert!((decoded[0].preset.gain - 1.25).abs() < 1e-4);
        assert!(decoded[0].rhythm_enabled);
        assert!((decoded[0].rhythm_bpm - 128.0).abs() < 1e-2);
    }
}

# Project Handoff: Rust 실시간 음성변조 프로그램

## 1. 프로젝트 개요 및 환경
- **목표:** 실시간 음성 변조(Pitch/Formant), 에코, 리듬 추가 및 외부 CLI/API 연동을 통한 타겟 목소리 비교·매칭 기능을 갖춘 데스크톱 애플리케이션.
- **언어:** Rust
- **개발 환경:** macOS (가상 마이크 테스트용 `BlackHole 2ch` 사용)
- **최종 실행 환경:** Windows `.exe` (`x86_64-pc-windows-msvc`, 가상 마이크 `VB-Cable` 연동)
- **배포/빌드 전략:** 순수 Rust 크레이트 단계에서는 macOS에서 `cargo-xwin` 크로스 컴파일, C++ FFI(Rubber Band 등) 도입 시 GitHub Actions `windows-latest` 러너 활용.

## 2. 프로젝트 구조 (Cargo Workspace)
```text
mimicub/
├── Cargo.toml
└── crates/
    ├── core-dsp/       # OS 의존성 없는 순수 DSP 연산 (Noise Gate, Pitch/Formant, Echo, Rhythm)
    ├── voice-matcher/  # 외부 CLI(음성 분석) 및 Voice API 호출, 프리셋 계산
    └── app/            # cpal 오디오 I/O + UI(egui 또는 Tauri) + OS별 분기 처리
```

## 3. 3계층 시스템 아키텍처
### Layer 1: 실시간 오디오 스레드 (`cpal`)
- **역할:** 마이크 입력 → DSP 체인 처리 → 스피커/가상 마이크 출력.
- **DSP 파이프라인:** 마이크 입력 → Noise Gate → Pitch / Formant → Echo → Rhythm 믹서 → 출력
- **입출력 분리:** `cpal` 입력 콜백과 출력 콜백 사이에 Lock-free 링버퍼(`rtrb`)를 두어 안전하게 샘플(`f32`) 전달.
- **공통 인터페이스:** 모든 이펙터는 `trait AudioEffect { fn process(&mut self, samples: &mut [f32]); }` 형태로 추상화.

### Layer 2: 비동기 워커 스레드 (`tokio`)
- **역할:** 무거운 I/O 작업 전담 (OS CLI 실행 `tokio::process::Command`, 외부 API 호출 `reqwest`).
- **목소리 매칭:** 내 목소리와 타겟 목소리 샘플을 비교 분석해 JSON 결과를 받은 뒤, Layer 2에서 파싱을 완료해 고정 크기 Rust 구조체(`DspPreset`)로 변환 후 전달.

### Layer 3: UI 스레드 (`egui` 추천 / 또는 Tauri)
- **역할:** 실시간 파라미터 슬라이더 제어, 프리셋 선택, 오디오 입출력 장치 선택 및 스트림 재시작.

### 계층 간 통신 규칙
- **Layer 3 → Layer 1 (단일 수치):** `Arc<AtomicU32>` (`f32::to_bits()` 활용, 락 없음)
- **Layer 3 / 2 → Layer 1 (프리셋/명령):** `rtrb` (SPSC Lock-free 링버퍼)
- **Layer 3 ↔ Layer 2 (비동기 요청/상태):** `tokio::sync::mpsc`

## 4. 핵심 개발 제약사항 (Strict Rules)
1. **Real-Time Safety (Layer 1):** 오디오 콜백 내부에서 `Mutex::lock`, 힙 동적 할당(`Vec::push`, `String`, `Box`), 파일/네트워크 I/O, JSON 파싱 절대 금지. 필요한 버퍼(Echo 순환 버퍼 등)는 초기화 시점에 미리 할당.
2. **Windows 호환성:**
   - 릴리즈 빌드 시 콘솔 창 숨김 적용: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
   - WASAPI 입출력 장치 간 샘플레이트 불일치(예: 48kHz vs 44.1kHz) 대응 고려 (`rubato` 리샘플링 등).
   - 외부 CLI 실행 경로 및 확장자(`.exe`)는 `PathBuf`와 `#[cfg(target_os = "...")]`로 추상화.

## 5. 구현 로드맵
> 학습용 6단계 세부 진행 순서 및 협업 규칙은 [AGENTS.md](./AGENTS.md)를 참고합니다.

- [ ] **Phase 1:** Cargo Workspace 세팅, `cpal` 마이크 패스스루 + `rtrb` 연결 + 기본 Echo 이펙터 구현 *(학습 Step 1~3)*
- [ ] **Phase 2:** Noise Gate, Pitch/Formant 변조, Rhythm 믹서/게이트 추가 *(학습 Step 4)*
- [ ] **Phase 3:** `voice-matcher` 크레이트 구현 (외부 CLI/API 연동 및 `DspPreset` 적용) *(학습 Step 5)*
- [ ] **Phase 4:** `egui` UI 결합 및 Windows `.exe` 크로스 컴파일 검증 *(학습 Step 6)*

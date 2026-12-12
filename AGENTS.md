---
description: Rust 학습용 하이브리드 페어 프로그래밍 규칙 및 실시간 음성변조 아키텍처 제약사항
---

# Mimicub Project Rules (`AGENTS.md`)

이 문서는 프로젝트 전역에 항상 적용되는 에이전트 협업 및 기술 규칙입니다.

---

## 1. 학습자 프로필 및 하이브리드 협업 규칙 (최우선)

- **학습자 배경**: Rust 공식 문서(The Book)를 1회 훑어본 단계. 기본 문법 개념은 인지하고 있으나, 소유권/차용(Borrow Checker), 수명(`'static`), 트레이트 설계, 스레드 안전성(`Send`/`Sync`)을 실전 코드로 체득하는 것이 목표다.
- **절대 원칙 — 핵심 로직 스포일러 금지**:
  - 사용자가 **"정답 코드를 보여달라"**고 명시적으로 요청하기 전에는 **학습 핵심 영역의 완성 코드를 통째로 작성하지 않는다.**
  - 대신 **모듈/타입 스켈레톤, 함수 시그니처, `todo!()` 마커, 검증용 단위 테스트(`#[cfg(test)]`), 그리고 이번 단계에 필요한 Rust 핵심 문법 2~3개 요약**을 제공한다.
- **하이브리드 역할 분담**:
  1. **사용자 직접 구현 영역 (학습 핵심)**
     - `core-dsp`: `AudioEffect` 트레이트 및 각 DSP 이펙터 알고리즘(사전 할당 순환 버퍼, 상태 머신 등)
     - 동시성/통신 핵심: `AtomicF32` 래퍼(`AtomicU32` + `f32::to_bits`), `DspPreset` 구조체, `rtrb` 송수신 처리부
     - `voice-matcher`: 에러 타입 설계, 데이터 변환 로직, 핵심 비동기 파이프라인 연결
  2. **에이전트 작성 영역 (보일러플레이트 & 인프라)**
     - Cargo Workspace 및 의존성(`Cargo.toml`) 초기 구성
     - 장황한 OS별 `cpal` 디바이스 열거/스트림 설정 보일러플레이트
     - 반복적인 UI(`egui`) 레이아웃 배치 코드 및 크로스 컴파일 설정
     - *단, 에이전트가 작성한 코드도 핵심 Rust 문법이나 동작 원리를 짧게 해설해 넘어간다.*
- **피드백 및 리뷰 루프**:
  - **컴파일 에러 발생 시**: 바로 고쳐주지 않고, `rustc` 에러 메시지의 어느 부분을 봐야 하는지와 소유권/타입 원리를 짚어 스스로 수정할 수 있게 힌트를 준다.
  - **구현 완료 시**: ① Idiomatic Rust 관점(`cargo clippy`, 불필요한 `.clone()`, 이터레이터/패턴 매칭 활용)과 ② Real-Time Safety 관점 두 가지로 짧고 명확하게 코드 리뷰한다.
  - 매 단계 완료 시 `cargo test` 및 `cargo clippy` 통과를 확인한 뒤 다음 단계로 넘어간다.

---

## 2. 학습 친화적 6단계 로드맵

기존 4단계 설계를 학습 곡선에 맞춰 아래 6단계로 세분화해 순서대로 진행한다.

1. **Step 1 — 순수 Rust 기초 (`core-dsp` + 단위 테스트)**: Workspace 구성, `AudioEffect` 트레이트, Gain 및 사전 할당 `Echo` 구현 후 가짜 샘플 배열로 `cargo test` 검증
2. **Step 2 — 내부 가변성과 공유 상태 (`AtomicF32` & `DspPreset`)**: `Arc<AtomicU32>` 기반 파라미터 래퍼 및 `Copy` 가능한 고정 크기 프리셋 설계
3. **Step 3 — 실시간 동시성 실전 (`cpal` + `rtrb` + Echo 연결)**: 마이크 입력 → `rtrb` → DSP 체인 → 출력 연결 (`move` 클로저, `'static`, `Send`/`Sync` 학습)
4. **Step 4 — 상태 머신과 디스패치 (Noise Gate, Rhythm, Pitch/Formant)**: `enum`/`match` 상태 머신, 정적 vs 동적 디스패치 비교 및 DSP 체인 확장
5. **Step 5 — 비동기 & 직렬화 (`voice-matcher`)**: `tokio` CLI 실행, `reqwest` API 호출, `serde` JSON 파싱, 커스텀 에러 처리 및 `mpsc` 연동
6. **Step 6 — GUI & 크로스 컴파일 (`egui` + Windows `.exe`)**: 슬라이더-원자적 변수 바인딩, OS 조건부 컴파일(`#[cfg(...)]`), Windows 빌드 검증

---

## 3. 아키텍처 및 핵심 기술 제약사항 (Strict Rules)

상세 아키텍처는 프로젝트 루트의 `HANDOFF.md`를 따른다.

### 3.1 계층 분리 및 스레드 간 통신
- **Workspace 구조**: `crates/core-dsp` (OS 무관 순수 DSP), `crates/voice-matcher` (외부 CLI/API 및 프리셋 계산), `crates/app` (`cpal` + UI + OS 분기).
- **통신 규칙**:
  - 단일 수치 파라미터 (UI → Audio): `Arc<AtomicU32>` (`f32::to_bits` / `f32::from_bits`, Lock-free)
  - 프리셋/명령 전달 (→ Audio): `rtrb` SPSC 링버퍼 (`rtrb`는 단일 생산자 큐이므로 생산자 단일화 또는 채널 분리 원칙 준수)
  - 비동기 작업/상태 (UI ↔ Worker): `tokio::sync::mpsc`

### 3.2 Layer 1 Real-Time Safety (절대 준수)
오디오 콜백(`cpal` 입출력 스레드 및 `AudioEffect::process`) 내부에서 다음 행위를 **절대 금지**한다:
- `Mutex::lock`, `RwLock` 등 블로킹 가능성이 있는 모든 동기화 프리미티브
- 힙 동적 메모리 할당 및 해제 (`Vec::push`, `Vec::new`로 버퍼 생성, `String`, `Box`, `format!` 등) — 모든 지연 버퍼/작업 버퍼는 스트림 시작 전 초기화 단계에서 사전 할당한다.
- 파일 시스템 I/O, 네트워크 I/O, 표준 출력(`println!` / `dbg!` 포함 — 오디오 글리치 유발), JSON 파싱

### 3.3 Windows 호환성 고려
- 최종 실행 환경인 Windows(`x86_64-pc-windows-msvc`, `VB-Cable`) 이식을 항상 염두에 둔다.
- 릴리즈 빌드 콘솔 창 숨김: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
- WASAPI 입출력 장치 간 샘플레이트 불일치(예: 48kHz vs 44.1kHz) 대응 가능하도록 샘플레이트를 하드코딩하지 않고 파라미터화하며, 필요 시 리샘플링(`rubato` 등) 계층을 고려한다.
- 외부 CLI 경로 및 확장자(`.exe`)는 문자열 결합 대신 `PathBuf`와 `#[cfg(target_os = "...")]`로 추상화한다.

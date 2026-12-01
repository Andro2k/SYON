# TTS integrado con Sherpa-ONNX Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reemplazar el proceso externo de Kokoro por el crate Rust `sherpa-onnx` y preparar el paquete para que el modelo y la librería se instalen sin acción manual.

**Architecture:** Mantener `TtsEngine` y `TtsHandle`; cambiar únicamente el adaptador `syon-tts-kokoro` para que cree `OfflineTts` una vez y genere WAVs en el proceso. El engine conserva la cola, el corte y `RodioPlayer`; el instalador se empaqueta aparte de este plan de código.

**Tech Stack:** Rust 2024, Tokio, Sherpa-ONNX 2.0.3, Kokoro multilingüe v1.0, Rodio.

**Spec:** `docs/designs/010-tts-sherpa-onnx-integrado.md`

## Global Constraints

- No usar un proceso externo para TTS.
- Mantener `TtsEngine::synthesize` y `AudioClip` sin cambiar al engine.
- Usar `sherpa-onnx = "=2.0.3"` y fijar el paquete Kokoro por manifiesto y huellas.
- Español por defecto: `lang = "es"`, hablante `53`, velocidad `1.0`.
- En una carga fallida no detener plataformas ni el engine.
- Sin añadir rutas manuales ni descargas al primer arranque.
- Actualizar ADR, dependencias, diseño, estado, paridad y walkthrough.

## Review Focus

- Modelo ausente o incompleto: fallar con `TtsError::NotAvailable`, no iniciar el engine.
- Archivos corruptos: rechazar por huella antes de cargar.
- Texto vacío o solo signos: conservar la validación de `SpeechText`.
- Cancelación mientras genera: el futuro debe detenerse y no dejar el WAV a medio escribir.
- Instalación Windows: DLLs y rutas relativas deben resolverse desde la ubicación real de SYON.

---

### Task 1: Aprobación documental y ADR

**Files:**
- Modify: `docs/designs/010-tts-sherpa-onnx-integrado.md`
- Modify: `docs/adr/0025-sherpa-onnx-integrado.md`
- Modify: `docs/designs/README.md`
- Modify: `docs/adr/README.md`
- Modify: `docs/estado.md`

- [ ] **Step 1:** Cambiar el estado del diseño a `Aceptado` y el ADR a `Aceptada`.
- [ ] **Step 2:** Confirmar que ambas tablas coinciden con los estados.
- [ ] **Step 3:** Ejecutar `cargo xtask docs-check`.
- [ ] **Step 4:** Confirmar P41 en curso y reservar el walkthrough `WT-0.6.0_04`.

### Task 2: Dependencia y configuración Rust

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/syon-tts-kokoro/Cargo.toml`
- Modify: `docs/deps.md`

**Interfaces:**
- Produce: dependencia exacta `sherpa-onnx = "=2.0.3"` disponible en el adaptador.

- [ ] **Step 1:** Añadir `sherpa-onnx = "=2.0.3"` al workspace con la función apropiada.
- [ ] **Step 2:** Añadir la dependencia al adaptador sin tocar crates ajenos.
- [ ] **Step 3:** Añadir la fila y riesgo en `docs/deps.md`.
- [ ] **Step 4:** Ejecutar `cargo check --workspace --locked`.

### Task 3: Reemplazo del adaptador

**Files:**
- Modify: `crates/syon-tts-kokoro/src/engine.rs`
- Modify: `crates/syon-tts-kokoro/src/lib.rs`
- Modify: `crates/syon-tts-kokoro/README.md`
- Test: pruebas dentro de `engine.rs`

**Interfaces:**
- Produces: `KokoroEngine::new(settings: &TtsKokoroSettings, model_dir: &Path) -> Result<Self, TtsError>`.
- Preserves: `impl TtsEngine for KokoroEngine`.

- [ ] **Step 1:** Escribir una prueba que falte al pedir síntesis con modelo ausente.
- [ ] **Step 2:** Verificar que falla con `TtsError::NotAvailable`.
- [ ] **Step 3:** Reemplazar `tokio::process::Command` por `OfflineTts`.
- [ ] **Step 4:** Configurar `kokoro.model`, `voices`, `tokens`, `lexicon`, `lang = "es"` y `length_scale`.
- [ ] **Step 5:** Crear `GenerationConfig { sid: 53, speed: 1.0, .. }`.
- [ ] **Step 6:** Guardar el resultado como WAV dentro de `out_dir` sin escribir texto al registro.
- [ ] **Step 7:** Ejecutar las pruebas del adaptador y corregir hasta verde.

### Task 4: Eliminación de rutas manuales

**Files:**
- Modify: `crates/syon-app/src/settings.rs`
- Modify: `crates/syon-storage-toml/src/format.rs`
- Modify: `crates/syon-engine/src/tts.rs`
- Modify: `crates/syon-engine/src/engine.rs`
- Test: pruebas de ajustes y engine

**Interfaces:**
- Produce: `TtsKokoroSettings` sin `executable`, `model_dir`, `lexicon` o `dict_dir`.
- Produce: resolución del modelo dentro de las rutas de instalación administradas por el engine.

- [ ] **Step 1:** Escribir una prueba de ajuste que rechace claves antiguas o las ignore con compatibilidad controlada.
- [ ] **Step 2:** Actualizar el modelo de ajustes y el almacén TOML.
- [ ] **Step 3:** Resolver el modelo desde el directorio de recursos instalado, nunca desde `PATH`.
- [ ] **Step 4:** Mantener valores por defecto para español, voz 53 y velocidad 1.0.
- [ ] **Step 5:** Ejecutar pruebas dirigidas de settings y engine.

### Task 5: Empaquetado Windows

**Files:**
- Create: `xtask/src/tts_bundle.rs`
- Modify: `xtask/src/main.rs`
- Create: `docs/tts-package-manifest.example.json`
- Test: prueba del manifiesto y huellas

**Interfaces:**
- Produce: tarea `cargo xtask bundle-tts` que comprueba el modelo y la librería.
- Produce: manifiesto con versión, nombre de archivo, tamaño y SHA-256.

- [ ] **Step 1:** Escribir una prueba con recursos válidos y otro con huella incorrecta.
- [ ] **Step 2:** Implementar inspección y validación de archivos.
- [ ] **Step 3:** Crear la estructura de recursos del instalador sin descargar desde internet.
- [ ] **Step 4:** Ejecutar la tarea con los recursos reales descargados una sola vez por el entorno de release.

### Task 6: Verificación e instalación en Windows

**Files:**
- Modify: `docs/estado.md`
- Modify: `docs/requirements/paridad.md`
- Create: `docs/walkthroughs/WT-0.6.0_04.md`

- [ ] **Step 1:** Ejecutar `cargo run --locked --bin syon -- tts "Hola, esta es una prueba de voz."`.
- [ ] **Step 2:** Verificar que el WAV suena con el altavoz predeterminado y no quedan procesos externos.
- [ ] **Step 3:** Comparar español: acentos, puntuación y nombres propios.
- [ ] **Step 4:** Ejecutar todas las comprobaciones del proyecto.
- [ ] **Step 5:** Pasar el diseño a `Implementado`, P41 a `Hecho` y cerrar con el walkthrough.


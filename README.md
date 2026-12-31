# pulse-dsp-web

[![Rust WASM Build & Test](https://github.com/bmwpddudis-stack/pulse-dsp-web/actions/workflows/ci.yml/badge.svg)](https://github.com/bmwpddudis-stack/pulse-dsp-web/actions/workflows/ci.yml)
[![Release WASM](https://github.com/bmwpddudis-stack/pulse-dsp-web/actions/workflows/release.yml/badge.svg)](https://github.com/bmwpddudis-stack/pulse-dsp-web/actions/workflows/release.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

**Zero-allocation Rust + WebAssembly DSP engine for Web Audio `AudioWorklet`** featuring anti-aliased **PolyBLEP** oscillators, nonlinear **ZDF-SVF** filters, and **4x oversampled** asymmetric saturation.

### [▶ ЗАПУСТИТЬ LIVE DEMO В БРАУЗЕРЕ (GitHub Pages)](https://bmwpddudis-stack.github.io/pulse-dsp-web/)

---

## Зачем использовать `pulse-dsp-web` вместо стандартных нод Web Audio API?

Стандартный Web Audio API (`OscillatorNode`, `BiquadFilterNode`, `WaveShaperNode`) ограничен ациклическим графом, буфером задержки в 128 сэмплов и цифровым алиасингом при агрессивном перегрузе. **`pulse-dsp-web`** обрабатывает звук по-сэмплово внутри выделенного аудио-потока без выделения памяти (*zero-allocation*):

| Характеристика | Стандартный Web Audio API | `pulse-dsp-web` (Rust + WASM) |
| :--- | :--- | :--- |
| **Точность таймингов** | Зависит от JS Main Thread и GC (`5–35 ms` джиттер) | **Абсолютная (1 сэмпл = `0.0208 ms` при 48 кГц)** |
| **Дисторшн и сатурация** | Алиасинг между нодами, «песок» на высоких | **4x Oversampling (192 кГц)** + фильтр Баттерворта |
| **Резонансный фильтр** | Линейный `BiquadFilterNode` (проваливает низ) | **ZDF-SVF (TPT)** с нелинейным `tanh` в петле |
| **Осцилляторы** | Ограниченные вейвтейблы | **PolyBLEP** (Sine, Saw, Square/PWM, Triangle) |
| **Обратная связь (Feedback)** | Минимум 128 сэмплов (`2.67 ms`) | **1 сэмпл (`0.02 ms`)** внутри цикла |
| **Детерминизм** | Разный звук в Chrome, Safari и Firefox | **100% побитово идентичный звук** везде |

---

## Быстрый старт (Установка в веб-проект за 60 секунд)

Вам **не нужно устанавливать Rust**, чтобы использовать движок в своём сайте или веб-приложении.

### Шаг 1. Скачайте готовый скомпилированный релиз
1. Перейдите во вкладку [**Releases**](https://github.com/bmwpddudis-stack/pulse-dsp-web/releases) и скачайте архив **`pulse-dsp-web-v0.1.0-wasm32.zip`**.
2. Распакуйте его в папку `public/` (или корень) вашего проекта. Внутри находятся:
   * `pkg/pulse_dsp_web_bg.wasm` — скомпилированное DSP-ядро WebAssembly.
   * `pkg/pulse_dsp_web.js` — JS-биндинги и TypeScript-типы (`.d.ts`).
   * `js/pulse-worklet-processor.js` — процессор `AudioWorklet`, читающий память WASM напрямую без копирования.
   * `js/pulse-dsp-client.js` — удобный JS-клиент для управления движком.

### Шаг 2. Подключите в HTML / JavaScript

> **Важно:** Браузеры загружают WebAssembly и `AudioWorklet` только по протоколу `http://` или `https://` (не через `file://`) и запускают `AudioContext` после клика пользователя.

```html
<!DOCTYPE html>
<html lang="ru">
<body>
  <button id="startBtn">▶ Запустить PulseDSP</button>

  <script type="module">
    import { PulseDspNode } from './js/pulse-dsp-client.js';

    document.getElementById('startBtn').addEventListener('click', async () => {
      // 1. Инициализируем AudioContext на 48 кГц
      const ctx = new AudioContext({ sampleRate: 48000 });

      // 2. Создаём узел Rust WASM внутри AudioWorklet
      const dsp = await PulseDspNode.create(ctx, {
        wasmUrl: './pkg/pulse_dsp_web_bg.wasm',
        jsUrl: './pkg/pulse_dsp_web.js',
        workletUrl: './js/pulse-worklet-processor.js'
      });

      // 3. Подключаем выход к динамикам
      dsp.connect(ctx.destination);

      // 4. Управляем DSP-параметрами в реальном времени
      dsp.setWaveform(1);      // 0: Sine, 1: Saw (PolyBLEP), 2: Square/PWM, 3: Triangle
      dsp.setFrequency(55.0);  // Частота осциллятора в Гц
      dsp.setCutoff(680.0);    // Частота среза фильтра ZDF-SVF (Гц)
      dsp.setResonance(0.75);  // Резонанс ZDF-SVF с tanh-насыщением (0.0 .. 0.98)
      dsp.setDrive(8.5);       // Гейн 4x оверсэмплинг сатуратора (1.0 .. 20.0)
      dsp.setGain(0.5);        // Выходная громкость (0.0 .. 1.0)
    });
  </script>
</body>
</html>
```

### Шаг 3. Локальный запуск сервера разработки

Запустите любой статический HTTP-сервер в папке с проектом:

```bash
# Вариант A: Python
python3 -m http.server 8080

# Вариант B: Node.js
npx serve .
```

Откройте `http://localhost:8080` в браузере и нажмите кнопку запуска.

---

## Справочник API (`PulseDspNode`)

* `PulseDspNode.create(audioContext, options)` — асинхронно загружает `.wasm`, регистрирует `AudioWorkletProcessor` и возвращает готовый узел.
* `setWaveform(id: number)` — выбор формы волны `PolyBLEP`: `0` (Sine), `1` (Sawtooth), `2` (Square/PWM), `3` (Triangle).
* `setFrequency(hz: number)` — базовая частота генератора в герцах.
* `setCutoff(hz: number)` — частота среза нелинейного фильтра `ZDF-SVF`.
* `setResonance(amount: number)` — резонанс фильтра (`0.0` – `0.98`) с мягким аналоговым ограничением внутри петли обратной связи.
* `setDrive(gain: number)` — уровень перегруза перед 4-кратным апсемплингом (`1.0` – `25.0`).
* `setGain(level: number)` — мастер-громкость на выходе графа.

---

## Сборка из исходников (для контрибьюторов)

Если вы хотите модифицировать DSP-ядро в `src/lib.rs` и скомпилировать `.wasm` самостоятельно:

```bash
# 1. Установить таргет WebAssembly и wasm-pack
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

# 2. Запустить модульные тесты DSP
cargo test --release

# 3. Собрать релизный WebAssembly бандл
wasm-pack build --target web --release --out-dir pkg
```

---

## Архитектура DSP-конвейера

```text
[PolyBLEP Oscillator] ──► [ZDF-SVF Nonlinear Filter (TPT + tanh)] ──► [4x Oversampler + Shaper + Butterworth AA] ──► [AudioWorklet Out]
```

* **Zero-Allocation Runtime:** весь буферный обмен между JS `AudioWorklet` и Rust происходит напрямую через указатели линейной памяти WebAssembly (`in_left_ptr`, `out_left_ptr`) без выделения памяти в куче и без срабатывания Garbage Collector.
* **Denormal Protection:** встроенная защита от денормализованных чисел с плавающей точкой исключает скачки нагрузки на CPU во время тишины.

## Лицензия

Распространяется под лицензией **Apache-2.0**. Подробнее см. в файле [LICENSE](LICENSE).

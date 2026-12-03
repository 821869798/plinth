//! 浏览器 Wasm 演练场内置示例工作区：直接嵌入 `docs/public/example/` 同源音乐与声学工作区。

/// 在内存虚拟文件系统（`/Sound & Acoustics Lab`）中写入同源示例工作区，
/// 返回 `(workspace_root, initial_file_path)`。`initial_file_path` 为空时直接进入纸页卡片主页。
pub fn seed_demo_workspace(_locale: &str) -> (&'static str, &'static str) {
    let root = "/Sound & Acoustics Lab";
    plinth_backend::vfs::reset();

    for dir in [
        "/Sound & Acoustics Lab",
        "/Sound & Acoustics Lab/Acoustics",
        "/Sound & Acoustics Lab/Gear History",
        "/Sound & Acoustics Lab/Music Theory",
        "/Sound & Acoustics Lab/Synthesis DSP",
        "/Sound & Acoustics Lab/.assets",
        "/Sound & Acoustics Lab/.plinth",
    ] {
        plinth_backend::vfs::seed_dir(dir);
    }

    plinth_backend::vfs::seed_file(
        "/Sound & Acoustics Lab/.plinth/config.json",
        br#"{
  "version": 1,
  "attribution": {
    "enabled": false,
    "showHighlights": false
  }
}
"#,
    );

    let files: &[(&str, &[u8])] = &[
        (
            "/Sound & Acoustics Lab/Sampling, Nyquist & Aliasing.md",
            include_bytes!("../../../docs/public/example/Sampling, Nyquist & Aliasing.md"),
        ),
        (
            "/Sound & Acoustics Lab/Harmonic Series & Temperament.md",
            include_bytes!("../../../docs/public/example/Harmonic Series & Temperament.md"),
        ),
        (
            "/Sound & Acoustics Lab/studio-rig-routing.json",
            include_bytes!("../../../docs/public/example/studio-rig-routing.json"),
        ),
        (
            "/Sound & Acoustics Lab/acoustic-room-sweep.csv",
            include_bytes!("../../../docs/public/example/acoustic-room-sweep.csv"),
        ),
        (
            "/Sound & Acoustics Lab/Acoustics/房间三维驻波与小空间声学治理.md",
            include_bytes!(
                "../../../docs/public/example/Acoustics/房间三维驻波与小空间声学治理.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Acoustics/STFT & Window Functions.md",
            include_bytes!("../../../docs/public/example/Acoustics/STFT & Window Functions.md"),
        ),
        (
            "/Sound & Acoustics Lab/Acoustics/Loudness Standards & LUFS.md",
            include_bytes!("../../../docs/public/example/Acoustics/Loudness Standards & LUFS.md"),
        ),
        (
            "/Sound & Acoustics Lab/Gear History/Century of Microphones & Transducers.md",
            include_bytes!(
                "../../../docs/public/example/Gear History/Century of Microphones & Transducers.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Gear History/Analog Tape Saturation & Transformers.md",
            include_bytes!(
                "../../../docs/public/example/Gear History/Analog Tape Saturation & Transformers.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Gear History/Preamp Impedance & Nearfield Monitoring.md",
            include_bytes!(
                "../../../docs/public/example/Gear History/Preamp Impedance & Nearfield Monitoring.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Gear History/historic-gear-catalog.csv",
            include_bytes!(
                "../../../docs/public/example/Gear History/historic-gear-catalog.csv"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Music Theory/为什么大七和弦听起来松弛.md",
            include_bytes!(
                "../../../docs/public/example/Music Theory/为什么大七和弦听起来松弛.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Music Theory/Church Modes & Modal Interchange.md",
            include_bytes!(
                "../../../docs/public/example/Music Theory/Church Modes & Modal Interchange.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Music Theory/Microtiming, Swing & Groove.md",
            include_bytes!(
                "../../../docs/public/example/Music Theory/Microtiming, Swing & Groove.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Music Theory/instrument-frequency-atlas.csv",
            include_bytes!(
                "../../../docs/public/example/Music Theory/instrument-frequency-atlas.csv"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Synthesis DSP/Zero-Allocation Biquad Filter in Rust.md",
            include_bytes!(
                "../../../docs/public/example/Synthesis DSP/Zero-Allocation Biquad Filter in Rust.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Synthesis DSP/Subtractive, FM & Wavetable Synthesis.md",
            include_bytes!(
                "../../../docs/public/example/Synthesis DSP/Subtractive, FM & Wavetable Synthesis.md"
            ),
        ),
        (
            "/Sound & Acoustics Lab/Synthesis DSP/synth-patch-bank.json",
            include_bytes!("../../../docs/public/example/Synthesis DSP/synth-patch-bank.json"),
        ),
        (
            "/Sound & Acoustics Lab/.assets/harmonic-series-plate.webp",
            include_bytes!("../../../docs/public/example/.assets/harmonic-series-plate.webp"),
        ),
        (
            "/Sound & Acoustics Lab/.assets/vintage-condenser-plate.webp",
            include_bytes!("../../../docs/public/example/.assets/vintage-condenser-plate.webp"),
        ),
        (
            "/Sound & Acoustics Lab/.assets/overtone-spectrum.svg",
            include_bytes!("../../../docs/public/example/.assets/overtone-spectrum.svg"),
        ),
        (
            "/Sound & Acoustics Lab/.assets/mic-polar-patterns.svg",
            include_bytes!("../../../docs/public/example/.assets/mic-polar-patterns.svg"),
        ),
        (
            "/Sound & Acoustics Lab/.assets/room-response-curve.svg",
            include_bytes!("../../../docs/public/example/.assets/room-response-curve.svg"),
        ),
    ];

    for (path, bytes) in files {
        plinth_backend::vfs::seed_file(path, bytes);
    }

    (root, "")
}

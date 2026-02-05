use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hound::{WavSpec, WavWriter};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct RecordingHandle {
    stop_flag: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<String>>,
}

impl RecordingHandle {
    pub fn stop(mut self) -> Result<String, String> {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.thread
            .take()
            .unwrap()
            .join()
            .map_err(|_| "Recording thread panicked".to_string())
    }
}

pub fn start_recording() -> Result<RecordingHandle, String> {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_flag_clone = stop_flag.clone();

    let thread = std::thread::spawn(move || {
        record_audio(stop_flag_clone).unwrap_or_else(|e| {
            eprintln!("Recording error: {e}");
            String::new()
        })
    });

    Ok(RecordingHandle {
        stop_flag,
        thread: Some(thread),
    })
}

fn record_audio(stop_flag: Arc<AtomicBool>) -> Result<String, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or("No input device available")?;

    eprintln!("[recorder] Using device: {:?}", device.name());

    let config = device
        .default_input_config()
        .map_err(|e| format!("Failed to get default input config: {e}"))?;

    let sample_rate = config.sample_rate().0;
    let channels = config.channels();

    eprintln!(
        "[recorder] Recording at {}Hz, {} channels, format: {:?}",
        sample_rate,
        channels,
        config.sample_format()
    );

    let wav_path = std::env::temp_dir().join("whisper_tauri_recording.wav");
    let wav_path_str = wav_path.to_string_lossy().to_string();

    // Record at native sample rate, mono, 32-bit float for best quality
    // Whisper will handle resampling internally
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let writer = WavWriter::create(&wav_path, spec)
        .map_err(|e| format!("Failed to create WAV file: {e}"))?;
    let writer = Arc::new(Mutex::new(Some(writer)));
    let writer_clone = writer.clone();

    let channels_usize = channels as usize;

    let err_fn = |err| eprintln!("[recorder] Stream error: {err}");

    let stream = match config.sample_format() {
        cpal::SampleFormat::I16 => {
            let writer = writer_clone;
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        if let Ok(mut guard) = writer.lock() {
                            if let Some(ref mut w) = *guard {
                                // Convert to mono by averaging channels, write as float
                                for chunk in data.chunks(channels_usize) {
                                    let sum: i32 = chunk.iter().map(|&s| s as i32).sum();
                                    let avg = sum / channels_usize as i32;
                                    let sample_f32 = avg as f32 / i16::MAX as f32;
                                    let _ = w.write_sample(sample_f32);
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build stream: {e}"))?
        }
        cpal::SampleFormat::F32 => {
            let writer = writer_clone;
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        if let Ok(mut guard) = writer.lock() {
                            if let Some(ref mut w) = *guard {
                                // Convert to mono by averaging channels
                                for chunk in data.chunks(channels_usize) {
                                    let sum: f32 = chunk.iter().sum();
                                    let avg = sum / channels_usize as f32;
                                    let _ = w.write_sample(avg);
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build stream: {e}"))?
        }
        cpal::SampleFormat::I32 => {
            let writer = writer_clone;
            device
                .build_input_stream(
                    &config.into(),
                    move |data: &[i32], _: &cpal::InputCallbackInfo| {
                        if let Ok(mut guard) = writer.lock() {
                            if let Some(ref mut w) = *guard {
                                for chunk in data.chunks(channels_usize) {
                                    let sum: i64 = chunk.iter().map(|&s| s as i64).sum();
                                    let avg = sum / channels_usize as i64;
                                    let sample_f32 = avg as f32 / i32::MAX as f32;
                                    let _ = w.write_sample(sample_f32);
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build stream: {e}"))?
        }
        format => return Err(format!("Unsupported sample format: {format:?}")),
    };

    stream
        .play()
        .map_err(|e| format!("Failed to start stream: {e}"))?;

    eprintln!("[recorder] Recording started...");

    while !stop_flag.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    drop(stream);

    // Finalize the WAV file
    if let Ok(mut guard) = writer.lock() {
        if let Some(w) = guard.take() {
            w.finalize()
                .map_err(|e| format!("Failed to finalize WAV: {e}"))?;
        }
    }

    eprintln!("[recorder] Recording saved to: {}", wav_path_str);

    Ok(wav_path_str)
}

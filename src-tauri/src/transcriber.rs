use std::process::Command;

pub fn transcribe(wav_path: &str, model: &str, language: &str) -> Result<String, String> {
    let script_path = get_script_path()?;
    let python_path = get_python_path();

    eprintln!("[transcriber] script: {}, python: {}, model: {}, lang: {}", script_path, python_path, model, language);

    let output = Command::new(&python_path)
        .arg(&script_path)
        .arg(model)
        .arg(wav_path)
        .arg(language)
        .output()
        .map_err(|e| format!("Failed to run transcription script: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Transcription failed: {stderr}"));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(text)
}

pub fn paste_text(text: &str) -> Result<(), String> {
    let mut child = Command::new("xclip")
        .args(["-selection", "clipboard"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to run xclip: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("Failed to write to xclip: {e}"))?;
    }

    child
        .wait()
        .map_err(|e| format!("xclip process error: {e}"))?;

    std::thread::sleep(std::time::Duration::from_millis(100));

    Command::new("xdotool")
        .args(["key", "--clearmodifiers", "ctrl+v"])
        .status()
        .map_err(|e| format!("Failed to run xdotool: {e}"))?;

    Ok(())
}

fn get_script_path() -> Result<String, String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Failed to get exe path: {e}"))?;
    let exe_dir = exe_path
        .parent()
        .ok_or("Failed to get exe parent dir")?;

    // Installed via deb: /usr/share/whisper-tauri/resources/transcribe.py
    // or /usr/lib/whisper-tauri/transcribe.py
    let candidates = [
        // Tauri bundled resources (deb install)
        exe_dir.join("../share/whisper-tauri/resources/transcribe.py"),
        exe_dir.join("../lib/whisper-tauri/transcribe.py"),
        // Next to binary
        exe_dir.join("transcribe.py"),
        // Dev mode paths
        exe_dir.join("../../../scripts/transcribe.py"),
        exe_dir.join("../../scripts/transcribe.py"),
        exe_dir.join("../scripts/transcribe.py"),
        // Project source
        std::path::PathBuf::from("/home/olgierd/Desktop/whisper_tauri/scripts/transcribe.py"),
    ];

    for candidate in &candidates {
        eprintln!("[transcriber] checking: {} -> {}", candidate.display(), candidate.exists());
        if candidate.exists() {
            return candidate
                .canonicalize()
                .map(|p| p.to_string_lossy().to_string())
                .map_err(|e| format!("Failed to canonicalize path: {e}"));
        }
    }

    Err("transcribe.py script not found".to_string())
}

fn get_python_path() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let venv_python = format!("{home}/.whisper-env/bin/python");
    if std::path::Path::new(&venv_python).exists() {
        venv_python
    } else {
        "python3".to_string()
    }
}

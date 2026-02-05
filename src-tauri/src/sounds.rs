use std::process::Command;

pub fn play_start_sound() {
    std::thread::spawn(|| {
        // Soft click sound for start
        let _ = Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/audio-volume-change.oga")
            .spawn();
    });
}

pub fn play_stop_sound() {
    std::thread::spawn(|| {
        let _ = Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/audio-volume-change.oga")
            .spawn();
    });
}

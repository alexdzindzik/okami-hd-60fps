use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct LogState {
    start: Instant,
    file: Option<File>,
}

static LOGGER: OnceLock<Mutex<LogState>> = OnceLock::new();

pub fn init(log_path: &Path, enabled: bool) {
    let file = if enabled {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(log_path)
            .ok()
    } else {
        None
    };

    if let Some(mtx) = LOGGER.get() {
        if let Ok(mut guard) = mtx.lock() {
            guard.file = file;
        }
    } else {
        let _ = LOGGER.set(Mutex::new(LogState {
            start: Instant::now(),
            file,
        }));
    }
}

pub fn set_enabled(log_path: &Path, enabled: bool) {
    let Some(mtx) = LOGGER.get() else {
        init(log_path, enabled);
        return;
    };
    if let Ok(mut guard) = mtx.lock() {
        if enabled && guard.file.is_none() {
            guard.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
                .ok();
        } else if !enabled {
            guard.file = None;
        }
    }
}

pub fn log(msg: &str) {
    let Some(mtx) = LOGGER.get() else {
        return;
    };
    if let Ok(mut guard) = mtx.lock() {
        let elapsed = guard.start.elapsed().as_secs_f64();
        if let Some(ref mut f) = guard.file {
            let _ = writeln!(f, "[{elapsed:8.3}s] {msg}");
            let _ = f.flush();
        }
    }
}

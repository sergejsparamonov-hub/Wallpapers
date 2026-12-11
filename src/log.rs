//! Log file %LOCALAPPDATA%\Wallpapers\wallpapers.log (kept below 1 MB: old part goes to wallpapers.log.old).

use std::io::Write;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

pub fn write(msg: &str) {
    let _g = LOCK.lock();
    let dir = crate::util::local_dir();
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("wallpapers.log");
    if std::fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = std::fs::rename(&p, dir.join("wallpapers.log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} UTC  {msg}", crate::util::datetime_str(crate::util::now()));
    }
}

#[macro_export]
macro_rules! logln {
    ($($a:tt)*) => { $crate::log::write(&format!($($a)*)) };
}

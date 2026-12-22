use std::path::PathBuf;
use std::process::{Command, Stdio};
pub fn spawn(args: &[&str]) -> Option<u32> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let id = child.id();
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Some(id)
}
pub fn allow_foreground() {}
fn autostart_file() -> Option<PathBuf> {
    let dir = if crate::config::is_test_instance() {
        crate::config::data_dir()
    } else {
        dirs::home_dir()?.join("Library/LaunchAgents")
    };
    Some(dir.join("local.remindo.plist"))
}
pub fn autostart_enabled() -> bool {
    autostart_file().is_some_and(|p| p.is_file())
}
pub fn set_autostart(on: bool) -> bool {
    let Some(path) = autostart_file() else {
        return false;
    };
    if !on {
        return !path.exists() || std::fs::remove_file(path).is_ok();
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let path_xml = exe
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>local.remindo</string>
<key>ProgramArguments</key><array><string>{path_xml}</string><string>--background</string></array>
<key>RunAtLoad</key><true/></dict></plist>"#
    );
    std::fs::create_dir_all(path.parent().unwrap()).is_ok() && std::fs::write(path, xml).is_ok()
}
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
}
pub fn cursor_area() -> Option<Area> {
    use core_graphics::{
        display::CGDisplay,
        event::CGEvent,
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    let p = CGEvent::new(CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?)
        .ok()?
        .location();
    for id in CGDisplay::active_displays().ok()? {
        let r = CGDisplay::new(id).bounds();
        if p.x >= r.origin.x
            && p.x < r.origin.x + r.size.width
            && p.y >= r.origin.y
            && p.y < r.origin.y + r.size.height
        {
            return Some(Area {
                x: r.origin.x as i32,
                y: r.origin.y as i32,
                w: r.size.width as i32,
                h: r.size.height as i32,
                scale: 1.,
            });
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn autostart_round_trips_in_a_test_folder() {
        let _env = crate::config::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("remindo-autostart-{}", std::process::id()));
        unsafe { std::env::set_var("REMINDO_DATA_DIR", &dir) };
        assert!(!autostart_enabled());
        assert!(set_autostart(true));
        assert!(autostart_enabled());
        assert!(set_autostart(false));
        assert!(!autostart_enabled());
        assert!(set_autostart(false));
        unsafe { std::env::remove_var("REMINDO_DATA_DIR") };
        let _ = std::fs::remove_dir_all(dir);
    }
}

//! Remindo's accessory application owns the status item and Carbon hotkey.
use crate::hotkey::Hotkey;
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::{mpsc, OnceLock};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS},
    window::WindowId,
};

enum Msg {
    Quit,
    Refresh,
    Bind(Hotkey, mpsc::Sender<Result<(), String>>),
}
static PROXY: OnceLock<EventLoopProxy<Msg>> = OnceLock::new();
fn send(msg: Msg) -> Result<(), String> {
    PROXY
        .get()
        .and_then(|p| p.send_event(msg).ok())
        .ok_or_else(|| "failed".into())
}
pub fn post_quit() {
    let _ = send(Msg::Quit);
}
pub fn refresh() {
    let _ = send(Msg::Refresh);
}
pub fn rebind(h: &Hotkey) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    send(Msg::Bind(h.clone(), tx))?;
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| "failed".to_owned())?
}
fn key(h: &Hotkey) -> Result<HotKey, String> {
    let mut parts = h.parts();
    let name = parts.pop().unwrap();
    parts.push(match name.as_str() {
        "Up" | "Down" | "Left" | "Right" => format!("Arrow{name}"),
        "Equals" => "Equal".into(),
        _ => name,
    });
    parts.join("+").parse().map_err(|_| "failed".into())
}
struct Loop<F> {
    setup: Option<F>,
    initial: Option<Hotkey>,
    manager: Option<GlobalHotKeyManager>,
    current: Option<HotKey>,
}
impl<F> Loop<F> {
    fn bind(&mut self, h: &Hotkey) -> Result<(), String> {
        let k = key(h)?;
        if Some(k) == self.current {
            return Ok(());
        }
        let m = self.manager.as_ref().ok_or("failed")?;
        m.register(k).map_err(|_| "taken")?;
        if let Some(old) = self.current {
            if m.unregister(old).is_err() {
                let _ = m.unregister(k);
                return Err("failed".into());
            }
        }
        self.current = Some(k);
        Ok(())
    }
}
impl<F: FnOnce(Result<(), String>)> ApplicationHandler<Msg> for Loop<F> {
    fn resumed(&mut self, _: &ActiveEventLoop) {
        if let Some(setup) = self.setup.take() {
            self.manager = GlobalHotKeyManager::new().ok();
            let result = self.initial.take().map_or(Ok(()), |h| self.bind(&h));
            setup(result);
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    fn user_event(&mut self, el: &ActiveEventLoop, event: Msg) {
        match event {
            Msg::Quit => el.exit(),
            Msg::Refresh => crate::tray::apply_pending(),
            Msg::Bind(h, tx) => {
                let _ = tx.send(self.bind(&h));
            }
        }
    }
}
pub fn run(initial: Option<Hotkey>, setup: impl FnOnce(Result<(), String>)) {
    let mut builder = EventLoop::<Msg>::with_user_event();
    builder
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false);
    let el = builder.build().expect("Remindo event loop");
    let _ = PROXY.set(el.create_proxy());
    GlobalHotKeyEvent::set_event_handler(Some(|ev: GlobalHotKeyEvent| {
        if ev.state == HotKeyState::Pressed {
            crate::daemon::open_popup_async();
        }
    }));
    let mut app = Loop {
        setup: Some(setup),
        initial,
        manager: None,
        current: None,
    };
    let _ = el.run_app(&mut app);
}
#[test]
fn shortcuts() {
    for spec in ["Ctrl+Alt+R", "Win+Shift+Space", "Ctrl+Left"] {
        assert!(key(&Hotkey::parse(spec).unwrap()).is_ok(), "{spec}");
    }
}

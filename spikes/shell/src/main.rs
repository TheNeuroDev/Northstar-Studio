//! A throwaway try of Northstar's own window. Not part of Northstar, never merged, never shipped.
//!
//! It opens one window on the engine Windows brings (WebView2), with a folder of its own for the
//! engine's data, points it at a made-up front door in this same program, and writes down what it
//! sees: which requests carried the window's key and which its cookie, what the engine's settings
//! are after ours were applied, which windows stand on the screen, and what a page can reach.
//! `run.ps1` beside it lists the processes and takes the pictures.

#[cfg(not(windows))]
fn main() {
    println!("This try is for Windows only.");
}

#[cfg(windows)]
fn main() {
    if let Err(why) = win::run() {
        win::say(&format!("STOPPED: {why}"));
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod win {
    use std::fmt::Write as _;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoop};
    use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
    use tao::window::{Icon, WindowBuilder};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_13, ICoreWebView2Environment7, ICoreWebView2Settings3,
        ICoreWebView2Settings4, ICoreWebView2Settings8,
    };
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GCLP_HICON, GetClassLongPtrW, GetClassNameW, GetWindowTextW,
        GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, IsWindowVisible, SendMessageW, WM_GETICON,
    };
    use windows::core::{BOOL, PCWSTR, PWSTR};
    use windows_core::Interface;
    use wry::{
        NewWindowResponse, PermissionKind, PermissionResponse, WebContext, WebViewBuilder,
        WebViewBuilderExtWindows, WebViewExtWindows,
    };

    /// What the window shows itself with on its first request, and the cookie it gets for it.
    /// Made up for this try: the real ones are random at every start.
    const KEY: &str = "try-key-0123456789";
    const COOKIE: &str = "try-cookie-9876543210";

    static REPORT: OnceLock<PathBuf> = OnceLock::new();

    pub fn say(line: &str) {
        println!("{line}");
        if let Some(path) = REPORT.get()
            && let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    fn arg(name: &str) -> Option<String> {
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            if a == name {
                return args.next();
            }
        }
        None
    }

    // ---------------------------------------------------------------- the made-up front door

    const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Northstar</title>
<style>body{background:#0b1020;color:#dfe6ff;font:16px system-ui;margin:40px}</style>
<h1>Northstar</h1><p id="p">The try is running.</p><input placeholder="a text box, for the right-click menu">
<script>
const out = {};
const within = (p, ms, name) => Promise.race([p, new Promise(r => setTimeout(() => r('no answer in ' + ms + ' ms (' + name + ')'), ms))]);
async function go() {
  out.load = sessionStorage.getItem('ran') ? 'again' : 'first';
  out.address = location.href;
  out.userAgent = navigator.userAgent;
  out.cookieAScriptCanRead = document.cookie || '(none)';
  out.secureContext = window.isSecureContext;
  out.hostObject = !!(window.chrome && window.chrome.webview);
  out.extensionApi = !!(window.chrome && window.chrome.runtime);
  try { const r = await fetch('/ping'); out.ping = r.status + ' ' + await r.text(); } catch (e) { out.ping = 'error ' + e; }
  if (out.load === 'first') {
    sessionStorage.setItem('ran', '1');
    out.stream = await new Promise(res => { let n = 0; const es = new EventSource('/stream');
      es.onmessage = () => { if (++n >= 2) { es.close(); res('got ' + n + ' messages'); } };
      es.onerror = () => { es.close(); res('error after ' + n); }; setTimeout(() => res('time ran out after ' + n), 9000); });
    out.passkeyApi = !!window.PublicKeyCredential;
    try { out.windowsHelloForPasskeys = await within(PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable(), 4000, 'hello'); } catch (e) { out.windowsHelloForPasskeys = 'error ' + e.name; }
    try { const p = await navigator.permissions.query({name: 'microphone'}); out.microphoneBefore = p.state; } catch (e) { out.microphoneBefore = 'error ' + e.name; }
    try { const s = await within(navigator.mediaDevices.getUserMedia({audio: true}), 6000, 'microphone');
      if (typeof s === 'string') out.microphone = s; else { out.microphone = 'given, tracks: ' + s.getAudioTracks().length; s.getTracks().forEach(t => t.stop()); } }
    catch (e) { out.microphone = e.name + ': ' + e.message; }
    try { const p = await navigator.permissions.query({name: 'microphone'}); out.microphoneAfter = p.state; } catch (e) { out.microphoneAfter = 'error ' + e.name; }
    try { const w = window.open('/second', '_blank'); out.secondWindow = w ? 'opened' : 'not opened'; } catch (e) { out.secondWindow = 'error ' + e.name; }
    try { const x = window.open('https://example.com/', '_blank'); out.outsideLink = x ? 'opened in the window' : 'not opened in the window'; } catch (e) { out.outsideLink = 'error ' + e.name; }
  }
  await fetch('/report', {method: 'POST', body: JSON.stringify(out, null, 1)});
  document.getElementById('p').textContent = 'The try has run (' + out.load + ').';
}
go();
</script>"#;

    const SECOND: &str = r#"<!doctype html><meta charset="utf-8"><title>Northstar, a second window</title>
<style>body{background:#0b1020;color:#dfe6ff;font:16px system-ui;margin:40px}</style><h1>A second window</h1>
<script>fetch('/report', {method: 'POST', body: JSON.stringify({secondWindowPage: 'loaded', cookieAScriptCanRead: document.cookie || '(none)'})});</script>"#;

    fn door(listener: TcpListener) {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = answer(stream);
            });
        }
    }

    fn answer(stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut first = String::new();
        reader.read_line(&mut first)?;
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let (mut key, mut cookie, mut length) = (false, false, 0usize);
        let mut fetch = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
            let Some((name, value)) = line.split_once(':') else { continue };
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
            match name.as_str() {
                "x-northstar-window" => key = value == KEY,
                "cookie" => cookie = value.split(';').any(|c| c.trim() == format!("nsw={COOKIE}")),
                "content-length" => length = value.parse().unwrap_or(0),
                "sec-fetch-dest" | "sec-fetch-mode" | "sec-fetch-site" => {
                    let _ = write!(fetch, " {}={value}", name.trim_start_matches("sec-fetch-"));
                }
                _ => {}
            }
        }
        let mut body = vec![0u8; length.min(65536)];
        reader.read_exact(&mut body)?;
        say(&format!(
            "door: {method} {path} | the window's key: {} | its cookie: {} |{fetch}",
            if key { "yes" } else { "no" },
            if cookie { "yes" } else { "no" }
        ));
        let mut stream = stream;
        let known = key || cookie;
        let give = |stream: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &str| {
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n{body}",
                body.len()
            )
        };
        if !known && path != "/report" {
            return give(&mut stream, "403 Forbidden", "text/plain; charset=utf-8", "", "Northstar runs in its own window.");
        }
        match (method.as_str(), path.as_str()) {
            ("GET", "/") => {
                let set = if key && !cookie {
                    format!("Set-Cookie: nsw={COOKIE}; HttpOnly; SameSite=Strict; Path=/\r\n")
                } else {
                    String::new()
                };
                give(&mut stream, "200 OK", "text/html; charset=utf-8", &set, PAGE)
            }
            ("GET", "/second") => give(&mut stream, "200 OK", "text/html; charset=utf-8", "", SECOND),
            ("GET", "/ping") => give(&mut stream, "200 OK", "text/plain; charset=utf-8", "", "pong"),
            ("GET", "/stream") => {
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?;
                for n in 0..4 {
                    write!(stream, "data: {n}\n\n")?;
                    stream.flush()?;
                    std::thread::sleep(Duration::from_millis(700));
                }
                Ok(())
            }
            ("POST", "/report") => {
                say(&format!("page: {}", String::from_utf8_lossy(&body).replace('\n', "")));
                give(&mut stream, "200 OK", "text/plain; charset=utf-8", "", "ok")
            }
            _ => give(&mut stream, "404 Not Found", "text/plain; charset=utf-8", "", "not here"),
        }
    }

    // ---------------------------------------------------------------- what stands on the screen

    fn wide(read: impl FnOnce(&mut [u16]) -> i32) -> String {
        let mut text = [0u16; 256];
        let n = read(&mut text).clamp(0, 256) as usize;
        String::from_utf16_lossy(text.get(..n).unwrap_or_default())
    }

    unsafe extern "system" fn each_window(hwnd: HWND, _: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let title = wide(|t| GetWindowTextW(hwnd, t));
                if !title.is_empty() {
                    let class = wide(|t| GetClassNameW(hwnd, t));
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    let big = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_BIG as usize)), None).0 != 0;
                    let small = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(ICON_SMALL as usize)), None).0 != 0;
                    let of_class = GetClassLongPtrW(hwnd, GCLP_HICON) != 0;
                    say(&format!(
                        "window: pid {pid} | class {class} | title \"{title}\" | its own icon: big {big}, small {small} | its class's icon: {of_class}"
                    ));
                }
            }
        }
        BOOL(1)
    }

    fn windows_on_screen() {
        say(&format!("windows on the screen (this program is pid {}):", std::process::id()));
        unsafe {
            let _ = EnumWindows(Some(each_window), LPARAM(0));
        }
    }

    // ---------------------------------------------------------------- what the engine says of itself

    fn yes_no(read: impl FnOnce(*mut BOOL) -> windows::core::Result<()>) -> String {
        let mut value = BOOL(0);
        match read(&mut value) {
            Ok(()) => if value.as_bool() { "on".into() } else { "off".into() },
            Err(e) => format!("could not be read ({e})"),
        }
    }

    fn text(read: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
        let mut value = PWSTR::null();
        match read(&mut value) {
            Ok(()) => webview2_com::take_pwstr(value),
            Err(e) => format!("could not be read ({e})"),
        }
    }

    fn engine(view: &wry::WebView) -> windows::core::Result<()> {
        unsafe {
            let core = view.webview();
            let env = view.environment();
            say(&format!("engine: version {}", text(|v| env.BrowserVersionString(v))));
            if let Ok(env7) = env.cast::<ICoreWebView2Environment7>() {
                say(&format!("engine: its data folder is {}", text(|v| env7.UserDataFolder(v))));
            }
            if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
                let profile = core13.Profile()?;
                say(&format!(
                    "engine: profile \"{}\" at {} | private mode: {}",
                    text(|v| profile.ProfileName(v)),
                    text(|v| profile.ProfilePath(v)),
                    yes_no(|v| profile.IsInPrivateModeEnabled(v))
                ));
            }
            let s = core.Settings()?;
            // The one the window library has no switch for: ask the engine itself, before reading.
            let reputation = match s.cast::<ICoreWebView2Settings8>() {
                Ok(s8) => {
                    let before = yes_no(|v| s8.IsReputationCheckingRequired(v));
                    let set = s8.SetIsReputationCheckingRequired(false);
                    format!("{before} at first, then {} (setting it off: {})", yes_no(|v| s8.IsReputationCheckingRequired(v)), if set.is_ok() { "accepted" } else { "refused" })
                }
                Err(e) => format!("this engine is too old to say ({e})"),
            };
            say(&format!("setting: address checks with Microsoft (reputation): {reputation}"));
            say(&format!("setting: developer tools: {}", yes_no(|v| s.AreDevToolsEnabled(v))));
            say(&format!("setting: the engine's right-click menu: {}", yes_no(|v| s.AreDefaultContextMenusEnabled(v))));
            say(&format!("setting: the status bar at the bottom: {}", yes_no(|v| s.IsStatusBarEnabled(v))));
            say(&format!("setting: the engine's own error pages: {}", yes_no(|v| s.IsBuiltInErrorPageEnabled(v))));
            say(&format!("setting: pages may talk to the program (web messages): {}", yes_no(|v| s.IsWebMessageEnabled(v))));
            say(&format!("setting: host objects for pages: {}", yes_no(|v| s.AreHostObjectsAllowed(v))));
            if let Ok(s3) = s.cast::<ICoreWebView2Settings3>() {
                say(&format!("setting: browser shortcut keys (F5, Ctrl+P, Ctrl+F and so on): {}", yes_no(|v| s3.AreBrowserAcceleratorKeysEnabled(v))));
            }
            if let Ok(s4) = s.cast::<ICoreWebView2Settings4>() {
                say(&format!("setting: offering to save passwords: {}", yes_no(|v| s4.IsPasswordAutosaveEnabled(v))));
                say(&format!("setting: filling in forms (autofill): {}", yes_no(|v| s4.IsGeneralAutofillEnabled(v))));
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------- the try

    pub fn run() -> Result<(), String> {
        let seconds: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(60);
        let data = PathBuf::from(arg("--data").ok_or("--data <folder> is missing")?);
        if let Some(report) = arg("--report") {
            let _ = std::fs::remove_file(&report);
            let _ = REPORT.set(PathBuf::from(report));
        }
        let app_id: Vec<u16> = "Northstar.Studio\0".encode_utf16().collect();
        let named = unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr())) };
        say(&format!("taskbar: the program named itself Northstar.Studio to Windows: {}", if named.is_ok() { "accepted" } else { "refused" }));
        for (name, value) in std::env::vars() {
            if name.to_ascii_uppercase().starts_with("WEBVIEW2_") {
                say(&format!("surroundings: {name} is set to \"{value}\""));
            }
        }

        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        std::thread::spawn(move || door(listener));
        let home = format!("http://localhost:{port}/");
        say(&format!("door: listening at {home} (on 127.0.0.1 only)"));

        let event_loop = EventLoop::new();
        let icon = arg("--icon").and_then(|p| match Icon::from_path(&p, None) {
            Ok(icon) => Some(icon),
            Err(e) => {
                say(&format!("icon: {p} could not be read ({e})"));
                None
            }
        });
        let window = WindowBuilder::new()
            .with_title("Northstar")
            .with_inner_size(LogicalSize::new(880.0, 560.0))
            .with_window_icon(icon.clone())
            .with_taskbar_icon(icon)
            .build(&event_loop)
            .map_err(|e| e.to_string())?;

        let mut context = WebContext::new(Some(data));
        let mut headers = http::HeaderMap::new();
        headers.insert("x-northstar-window", http::HeaderValue::from_static(KEY));
        let origin = home.trim_end_matches('/').to_string();
        let (inside, inside_too) = (origin.clone(), origin.clone());
        let started = Instant::now();
        let view = WebViewBuilder::new_with_web_context(&mut context)
            .with_url_and_headers(&home, headers)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_default_context_menus(false)
            .with_browser_extensions_enabled(false)
            .with_permission_handler(|kind| {
                let answer = matches!(kind, PermissionKind::Microphone);
                say(&format!("asked: a page asks for {kind:?}: {}", if answer { "given" } else { "refused" }));
                if answer { PermissionResponse::Allow } else { PermissionResponse::Deny }
            })
            .with_navigation_handler(move |url| {
                let stays = url.starts_with(&inside);
                say(&format!("going to {url}: {}", if stays { "let through" } else { "stopped" }));
                stays
            })
            .with_new_window_req_handler(move |url, _| {
                let ours = url.starts_with(&inside_too);
                say(&format!(
                    "a page opens a new window for {url}: {}",
                    if ours { "let through, as the engine does it by itself" } else { "stopped (Northstar would hand it to the everyday browser)" }
                ));
                if ours { NewWindowResponse::Allow } else { NewWindowResponse::Deny }
            })
            .build(&window)
            .map_err(|e| format!("the window's engine did not start: {e}"))?;
        say(&format!("window: the engine started after {} ms", started.elapsed().as_millis()));
        let hwnd = window.hwnd();
        say(&format!("window: its handle is {hwnd}"));

        let mut step = 0;
        event_loop.run(move |event, _, flow| {
            *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250));
            if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
                say("window: closed by hand");
                *flow = ControlFlow::Exit;
                return;
            }
            let t = started.elapsed().as_secs();
            if step == 0 && t >= 9 {
                step = 1;
                if let Err(e) = engine(&view) {
                    say(&format!("engine: could not be asked ({e})"));
                }
                windows_on_screen();
            } else if step == 1 && t >= 24 {
                step = 2;
                say("step: loading the page again, as F5 would");
                if let Err(e) = view.reload() {
                    say(&format!("step: failed ({e})"));
                }
            } else if step == 2 && t >= 29 {
                step = 3;
                say("step: going to the start page again, with no key sent");
                if let Err(e) = view.load_url(&home) {
                    say(&format!("step: failed ({e})"));
                }
            } else if step == 3 && t >= seconds {
                step = 4;
                windows_on_screen();
                say("the try is over");
                *flow = ControlFlow::Exit;
            }
        });
    }
}

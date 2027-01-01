//! A throwaway try of Northstar's own window. Not part of Northstar, never merged, never shipped.
//!
//! It opens one window on the engine Windows brings (WebView2), with a folder of its own for the
//! engine's data, points it at a made-up front door in this same program, and writes down what it
//! sees: which requests carried the window's key and which its cookie, what the engine's settings
//! are after ours were applied, which windows stand on the screen, what a page can reach, and
//! every address outside this computer that the engine asks for (all of its traffic goes through
//! a small pass-through in this program that notes the names).
//!
//! Two ways of starting the engine, to compare: `--mode plain` leaves everything to the window
//! library, `--mode hard` makes the engine's surroundings itself with the switches Northstar would
//! set. `run.ps1` beside it lists the processes and takes the pictures.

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
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget};
    use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
    use tao::window::{Icon, Window, WindowBuilder};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2_13, ICoreWebView2Environment,
        ICoreWebView2Environment7, ICoreWebView2EnvironmentOptions, ICoreWebView2Settings3,
        ICoreWebView2Settings4, ICoreWebView2Settings8,
    };
    use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
    use windows::Win32::Foundation::{E_POINTER, E_UNEXPECTED, HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GCLP_HICON, GetClassLongPtrW, GetClassNameW, GetWindowTextW,
        GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, IsWindowVisible, SendMessageW, WM_GETICON,
    };
    use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};
    use windows_core::Interface;
    use wry::{
        NewWindowResponse, PermissionKind, PermissionResponse, ProxyConfig, ProxyEndpoint,
        WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
    };

    /// What the window shows itself with on its first request, and the cookie it gets for it.
    /// Made up for this try: the real ones are random at every start.
    const KEY: &str = "try-key-0123456789";
    const COOKIE: &str = "try-cookie-9876543210";

    /// What the window library passes by itself (it must be repeated once we pass our own).
    const LIBRARY_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
    /// What Northstar would add, to be tried here: each is a switch of the engine's family.
    const QUIET_ARGS: &str = "--disable-component-update --disable-background-networking --disable-domain-reliability --no-pings --disable-sync";

    static REPORT: OnceLock<PathBuf> = OnceLock::new();
    static STARTED: OnceLock<Instant> = OnceLock::new();

    fn ms() -> u128 {
        STARTED.get().map_or(0, |s| s.elapsed().as_millis())
    }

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

    fn flag(name: &str) -> bool {
        std::env::args().skip(1).any(|a| a == name)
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
  out.cookieAScriptCanRead = document.cookie || '(none)';
  out.secureContext = window.isSecureContext;
  out.hostObject = !!(window.chrome && window.chrome.webview);
  try { window.chrome.webview.postMessage('hello'); out.messageToTheProgram = 'sent'; } catch (e) { out.messageToTheProgram = 'refused: ' + e.name; }
  out.extensionApi = !!(window.chrome && window.chrome.runtime);
  try { const r = await fetch('/ping'); out.ping = r.status + ' ' + await r.text(); } catch (e) { out.ping = 'error ' + e; }
  if (out.load === 'first') {
    sessionStorage.setItem('ran', '1');
    out.userAgent = navigator.userAgent;
    out.stream = await new Promise(res => { let n = 0; const es = new EventSource('/stream');
      es.onmessage = () => { if (++n >= 2) { es.close(); res('got ' + n + ' messages'); } };
      es.onerror = () => { es.close(); res('error after ' + n); }; setTimeout(() => res('time ran out after ' + n), 9000); });
    out.passkeyApi = !!window.PublicKeyCredential;
    try { out.windowsHelloForPasskeys = await within(PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable(), 4000, 'hello'); } catch (e) { out.windowsHelloForPasskeys = 'error ' + e.name; }
    try { const s = await within(navigator.mediaDevices.getUserMedia({audio: true}), 6000, 'microphone');
      if (typeof s === 'string') out.microphone = s; else { out.microphone = 'given, tracks: ' + s.getAudioTracks().length; s.getTracks().forEach(t => t.stop()); } }
    catch (e) { out.microphone = e.name + ': ' + e.message; }
    try { const w = window.open('/second', '_blank'); out.secondWindow = w ? 'the page got a handle to it' : 'the page got no handle to it'; } catch (e) { out.secondWindow = 'error ' + e.name; }
    try { const x = window.open('https://example.com/', '_blank'); out.outsideLink = x ? 'opened in the window' : 'not opened in the window'; } catch (e) { out.outsideLink = 'error ' + e.name; }
  }
  await fetch('/report', {method: 'POST', body: JSON.stringify(out)});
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
            "door, {} ms: {method} {path} | the window's key: {} | its cookie: {} |{fetch}",
            ms(),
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
        if !known {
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

    // ---------------------------------------------------------------- the way out, with a notebook

    /// Everything the engine sends beyond this computer passes here, so that each name is noted.
    /// It changes nothing: the connection is handed on as it is.
    fn way_out(listener: TcpListener) {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = hand_on(stream);
            });
        }
    }

    fn hand_on(mut client: TcpStream) -> std::io::Result<()> {
        let mut reader = BufReader::new(client.try_clone()?);
        let mut first = String::new();
        reader.read_line(&mut first)?;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
        }
        let mut parts = first.split_whitespace();
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        say(&format!("outside, {} s: {method} {target}", ms() / 1000));
        if method != "CONNECT" {
            return client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        let Ok(server) = TcpStream::connect(target) else {
            return client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        };
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
        let (mut from_client, mut to_server) = (client.try_clone()?, server.try_clone()?);
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut from_client, &mut to_server);
            let _ = to_server.shutdown(Shutdown::Write);
        });
        let mut server = server;
        let _ = std::io::copy(&mut server, &mut client);
        let _ = client.shutdown(Shutdown::Both);
        Ok(())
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

    /// The switches the window library has no name for: asked of the engine itself.
    fn harden(view: &WebView) -> windows::core::Result<()> {
        unsafe {
            let s = view.webview().Settings()?;
            let done = |what: &str, r: windows::core::Result<()>| say(&format!("set: {what}: {}", if r.is_ok() { "accepted" } else { "refused" }));
            done("pages may not talk to the program", s.SetIsWebMessageEnabled(false));
            done("no host objects for pages", s.SetAreHostObjectsAllowed(false));
            done("no error pages of the engine's own", s.SetIsBuiltInErrorPageEnabled(false));
            if let Ok(s8) = s.cast::<ICoreWebView2Settings8>() {
                done("no address checks with Microsoft", s8.SetIsReputationCheckingRequired(false));
            }
        }
        Ok(())
    }

    fn engine(view: &WebView) -> windows::core::Result<()> {
        unsafe {
            let core = view.webview();
            let env = view.environment();
            say(&format!("engine: version {}", text(|v| env.BrowserVersionString(v))));
            if let Ok(env7) = env.cast::<ICoreWebView2Environment7>() {
                say(&format!("engine: its data folder is {}", text(|v| env7.UserDataFolder(v))));
            }
            if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
                let profile = core13.Profile()?;
                say(&format!("engine: profile at {} | private mode: {}", text(|v| profile.ProfilePath(v)), yes_no(|v| profile.IsInPrivateModeEnabled(v))));
            }
            let s = core.Settings()?;
            if let Ok(s8) = s.cast::<ICoreWebView2Settings8>() {
                say(&format!("setting: address checks with Microsoft (reputation): {}", yes_no(|v| s8.IsReputationCheckingRequired(v))));
            }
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

    /// The engine's surroundings made by this program, not by the window library: our own start
    /// arguments, crash reports kept on this computer, and the data folder for this program alone.
    fn surroundings(data: &Path, args: &str) -> Result<ICoreWebView2Environment, String> {
        let (tx, rx) = mpsc::channel();
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe {
            options.set_additional_browser_arguments(args.to_string());
            options.set_are_browser_extensions_enabled(false);
            options.set_allow_single_sign_on_using_os_primary_account(false);
            options.set_is_custom_crash_reporting_enabled(true);
            options.set_exclusive_user_data_folder_access(true);
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(data.as_os_str()),
                &ICoreWebView2EnvironmentOptions::from(options),
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, environment| {
                    let result = error.and_then(|()| environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                    tx.send(result).map_err(|_| windows::core::Error::from(E_UNEXPECTED))
                })),
            )
            .map_err(|e| e.to_string())?;
        }
        webview2_com::wait_with_pump(rx).map_err(|e| format!("{e:?}"))?.map_err(|e| e.to_string())
    }

    // ---------------------------------------------------------------- the try

    struct Plan {
        hard: bool,
        no_windows: bool,
        origin: String,
        home: String,
        env: Option<ICoreWebView2Environment>,
        opener: tao::event_loop::EventLoopProxy<String>,
    }

    /// The settings every window of the try gets, first or second.
    fn dressed<'a>(builder: WebViewBuilder<'a>, plan: &Plan) -> WebViewBuilder<'a> {
        let (inside, inside_too) = (plan.origin.clone(), plan.origin.clone());
        let (hard, no_windows, opener) = (plan.hard, plan.no_windows, plan.opener.clone());
        let builder = builder
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_default_context_menus(false)
            .with_browser_extensions_enabled(false)
            .with_browser_accelerator_keys(!hard)
            .with_ipc_handler(|message| say(&format!("message: the program received \"{}\" from a page", message.body())))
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
                if !url.starts_with(&inside_too) {
                    say(&format!("a page opens a new window for {url}: stopped (Northstar would hand it to the everyday browser)"));
                    NewWindowResponse::Deny
                } else if no_windows {
                    say(&format!("a page opens a new window for {url}: refused"));
                    NewWindowResponse::Deny
                } else if hard {
                    say(&format!("a page opens a new window for {url}: the engine's own is refused, the program opens one of its own"));
                    let _ = opener.send_event(url);
                    NewWindowResponse::Deny
                } else {
                    say(&format!("a page opens a new window for {url}: let through, as the engine does it by itself"));
                    NewWindowResponse::Allow
                }
            });
        match &plan.env {
            Some(env) => builder.with_environment(env.clone()),
            None => builder,
        }
    }

    fn frame<T>(target: &EventLoopWindowTarget<T>, title: &str, icon: Option<Icon>, size: (f64, f64)) -> Result<Window, String> {
        WindowBuilder::new()
            .with_title(title)
            .with_inner_size(LogicalSize::new(size.0, size.1))
            .with_window_icon(icon.clone())
            .with_taskbar_icon(icon)
            .build(target)
            .map_err(|e| e.to_string())
    }

    pub fn run() -> Result<(), String> {
        let started = *STARTED.get_or_init(Instant::now);
        let seconds: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(60);
        let hard = arg("--mode").as_deref() == Some("hard");
        let data = PathBuf::from(arg("--data").ok_or("--data <folder> is missing")?);
        if let Some(report) = arg("--report") {
            let _ = std::fs::remove_file(&report);
            let _ = REPORT.set(PathBuf::from(report));
        }
        say(&format!("mode: {}", if hard { "hard (the program makes the engine's surroundings and sets Northstar's switches)" } else { "plain (all left to the window library)" }));
        if flag("--no-app-id") {
            say("taskbar: the program gave Windows no name of its own for the taskbar");
        } else {
            let app_id: Vec<u16> = "Northstar.Studio\0".encode_utf16().collect();
            let named = unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr())) };
            say(&format!("taskbar: the program named itself Northstar.Studio to Windows: {}", if named.is_ok() { "accepted" } else { "refused" }));
        }
        for (name, value) in std::env::vars() {
            if name.to_ascii_uppercase().starts_with("WEBVIEW2_") {
                say(&format!("surroundings: {name} is set to \"{value}\""));
            }
        }

        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        std::thread::spawn(move || door(listener));
        let out = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let out_port = out.local_addr().map_err(|e| e.to_string())?.port();
        std::thread::spawn(move || way_out(out));
        let home = format!("http://localhost:{port}/");
        say(&format!("door: listening at {home} (on 127.0.0.1 only); the way out with the notebook is at 127.0.0.1:{out_port}"));

        let event_loop = EventLoopBuilder::<String>::with_user_event().build();
        let icon = arg("--icon").and_then(|p| match Icon::from_path(&p, None) {
            Ok(icon) => Some(icon),
            Err(e) => {
                say(&format!("icon: {p} could not be read ({e})"));
                None
            }
        });
        let window = frame(&event_loop, "Northstar", icon.clone(), (820.0, 520.0))?;

        let env = if hard {
            let args = format!("{LIBRARY_ARGS} {QUIET_ARGS} --proxy-server=http://127.0.0.1:{out_port}");
            say(&format!("engine: started by this program with: {args}"));
            Some(surroundings(&data, &args)?)
        } else {
            None
        };
        let plan = Plan {
            hard,
            no_windows: flag("--no-windows"),
            origin: home.trim_end_matches('/').to_string(),
            home: home.clone(),
            env,
            opener: event_loop.create_proxy(),
        };
        let mut context = WebContext::new(Some(data));
        let mut headers = http::HeaderMap::new();
        headers.insert("x-northstar-window", http::HeaderValue::from_static(KEY));
        let before = Instant::now();
        let builder = if hard {
            WebViewBuilder::new()
        } else {
            WebViewBuilder::new_with_web_context(&mut context).with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
                host: "127.0.0.1".into(),
                port: out_port.to_string(),
            }))
        };
        let view = dressed(builder.with_url_and_headers(&home, headers), &plan)
            .build(&window)
            .map_err(|e| format!("the window's engine did not start: {e}"))?;
        say(&format!("window: the engine started after {} ms ({} ms since the program began)", before.elapsed().as_millis(), ms()));
        if hard && let Err(e) = harden(&view) {
            say(&format!("set: the engine could not be asked ({e})"));
        }

        // The steps below go by the clock. In the third and fourth rounds the window library's own "wake me at this time"
        // stopped waking the program in some tries (it sat alive and answering, and did its next step only when something
        // else touched its window). So a thread of the program's own wakes the window four times a second, unless told not to.
        if !flag("--library-clock") {
            let ticker = event_loop.create_proxy();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(250));
                    if ticker.send_event(String::new()).is_err() {
                        break;
                    }
                }
            });
            say("clock: the program wakes its window itself, four times a second");
        } else {
            say("clock: left to the window library");
        }

        let mut step = 0;
        let mut more: Vec<(Window, WebView)> = Vec::new();
        let mut view = Some(view);
        event_loop.run(move |event, target, flow| {
            *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250));
            match event {
                Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                    say("window: closed by hand");
                    *flow = ControlFlow::Exit;
                    return;
                }
                Event::UserEvent(url) if !url.is_empty() => {
                    let made = frame(target, "Northstar", icon.clone(), (560.0, 360.0)).and_then(|w| {
                        let v = dressed(WebViewBuilder::new().with_url(&url), &plan).build(&w).map_err(|e| e.to_string())?;
                        if let Err(e) = harden(&v) {
                            say(&format!("set: the second window's engine could not be asked ({e})"));
                        }
                        Ok((w, v))
                    });
                    match made {
                        Ok(pair) => {
                            say(&format!("window: the program's own second window is open for {url}"));
                            more.push(pair);
                        }
                        Err(e) => say(&format!("window: the second window failed ({e})")),
                    }
                    return;
                }
                _ => {}
            }
            let t = started.elapsed().as_secs();
            let Some(first) = view.as_ref() else { return };
            if step == 0 && t >= 12 {
                step = 1;
                if let Err(e) = engine(first) {
                    say(&format!("engine: could not be asked ({e})"));
                }
                windows_on_screen();
            } else if step == 1 && t >= 26 {
                step = 2;
                say("step: loading the page again, as F5 would");
                if let Err(e) = first.reload() {
                    say(&format!("step: failed ({e})"));
                }
            } else if step == 2 && t >= 31 {
                step = 3;
                say("step: going to the start page again, with no key sent");
                if let Err(e) = first.load_url(&plan.home) {
                    say(&format!("step: failed ({e})"));
                }
            } else if step == 3 && t >= seconds {
                step = 4;
                say("step: closing the engine in order, then the program");
                say(&format!("step: {} more window(s) to close first", more.len()));
                for (_, v) in more.drain(..) {
                    let closed = unsafe { v.controller().Close() };
                    say(&format!("step: a second window's engine was told to close: {}", if closed.is_ok() { "accepted" } else { "refused" }));
                }
                if let Some(v) = view.take() {
                    let closed = unsafe { v.controller().Close() };
                    say(&format!("step: the engine was told to close: {}", if closed.is_ok() { "accepted" } else { "refused" }));
                }
                say("the try is over");
                *flow = ControlFlow::Exit;
            }
        });
    }
}

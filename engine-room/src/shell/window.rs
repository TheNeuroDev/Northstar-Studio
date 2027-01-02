//! The window itself, on Windows: one window of Northstar's with the engine that Windows brings (WebView2) inside it.
//!
//! How it is closed off was measured before it was built (five runs of a throwaway program on a Windows machine, Jan 2027):
//! - Northstar starts the engine itself, with its own start arguments. Left to the window library, the idle engine asked two
//!   of Microsoft's addresses within two minutes; with these arguments it asked nothing in ten.
//! - The engine's folder is for this program alone, its crash reports stay on this computer, and it takes no extensions and
//!   no sign-in from Windows.
//! - Off in every window: pages talking to the program, objects of the program for pages, the engine's own error pages, its
//!   right-click menu, its shortcut keys (F5, Ctrl+P and the like; copy and paste stay), its status bar, developer tools,
//!   saving passwords, filling in forms, and address checks with Microsoft.
//! - Every window is Northstar's own: one that the engine wants to open is refused, and the program opens its own for it.
//! - At the end the engine is closed in order: then it was gone within a second. (Killed by force, it was gone as fast.)
//! - Nothing in here waits for the window library's clock ("wake me at this time"): it stopped waking the program in four
//!   tries. Whatever is timed is timed by a thread, which wakes the window with a message.
//! - The program gives Windows no taskbar name of its own: with one, the taskbar showed a plain icon instead of the star.
use super::{Ask, for_the_browser, inside, key, origin};
use axum::http::{HeaderMap, HeaderValue};
use std::{path::Path, sync::mpsc, time::Duration};
use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget}, platform::windows::{IconExtWindows, WindowBuilderExtWindows}, window::{Icon, Theme, Window, WindowBuilder}};
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::{CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions, ICoreWebView2Settings8}};
use windows_wv::{Win32::{Foundation::{E_POINTER, E_UNEXPECTED}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow}}}, core::{HSTRING, Interface, PCWSTR, w}};
use wry::{NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

/// What the window library would start the engine with: no pop-up bars of Edge's own, and no address checks with Microsoft.
const AS_THE_LIBRARY: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
/// And Northstar's own: the engine fetches nothing by itself and reports nothing.
const QUIET: &str = "--disable-component-update --disable-background-networking --disable-domain-reliability --no-pings --disable-sync";
/// Every window says this and nothing else: Task Manager shows a window's title.
const TITLE: &str = "Northstar";
/// The page's own dark, so that nothing white shows before the page does.
const DARK: (u8, u8, u8, u8) = (7, 8, 13, 255);

enum Wake {
    /// A page asked for a window of its own for this address of Northstar's.
    Open(String),
    /// A page is there, or it took too long: show what is still hidden.
    Show,
}

/// Is Northstar's window open already? Then it comes to the front, and no second one starts.
pub fn show_the_open_one() -> bool {
    unsafe {
        let Ok(open) = FindWindowW(w!("Window Class"), w!("Northstar")) else { return false };
        if open.is_invalid() { return false; }
        if IsIconic(open).as_bool() { let _ = ShowWindow(open, SW_RESTORE); }
        let _ = SetForegroundWindow(open);
        true
    }
}

/// The engine's surroundings, made by this program and not by the window library.
fn surroundings(data: &Path) -> Result<ICoreWebView2Environment, String> {
    let (tx, rx) = mpsc::channel();
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(format!("{AS_THE_LIBRARY} {QUIET}"));
        options.set_are_browser_extensions_enabled(false);
        options.set_allow_single_sign_on_using_os_primary_account(false);
        options.set_is_custom_crash_reporting_enabled(true); // "custom" means: not sent to Microsoft
        options.set_exclusive_user_data_folder_access(true);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, environment| {
                let result = error.and_then(|()| environment.ok_or_else(|| windows_wv::core::Error::from(E_POINTER)));
                tx.send(result).map_err(|_| windows_wv::core::Error::from(E_UNEXPECTED))
            })),
        )
        .map_err(|e| e.to_string())?;
    }
    webview2_com::wait_with_pump(rx).map_err(|e| format!("{e:?}"))?.map_err(|e| e.to_string())
}
/// An engine that a window left behind still holds the folder for a moment: it was gone within a second each time it was
/// tried, so this waits and asks again before it gives up.
fn surroundings_patiently(data: &Path) -> Result<ICoreWebView2Environment, String> {
    let mut last = String::new();
    for pause in [0, 1200, 2500] {
        std::thread::sleep(Duration::from_millis(pause));
        match surroundings(data) { Ok(e) => return Ok(e), Err(e) => last = e }
    }
    Err(format!("Northstar's window could not start its engine (Microsoft's WebView2, which Windows brings): {last}"))
}

/// The switches the window library has no name for: asked of the engine itself.
fn harden(view: &WebView) -> windows_wv::core::Result<()> {
    unsafe {
        let s = view.webview().Settings()?;
        s.SetIsWebMessageEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsBuiltInErrorPageEnabled(false)?;
        s.SetIsStatusBarEnabled(false)?;
        s.cast::<ICoreWebView2Settings8>()?.SetIsReputationCheckingRequired(false)
    }
}

fn hand_to_the_browser(url: &str) {
    if !for_the_browser(url) { crate::log::line("window: an address that is no web page was asked for, and dropped"); return; }
    unsafe { let _ = ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}

/// What every window gets, the first and any further one.
fn dressed<'a>(builder: WebViewBuilder<'a>, origin: &str, env: &ICoreWebView2Environment, wake: &EventLoopProxy<Wake>) -> WebViewBuilder<'a> {
    let (stays, ours) = (origin.to_string(), origin.to_string());
    let (opener, shower) = (wake.clone(), wake.clone());
    builder
        .with_environment(env.clone())
        .with_background_color(DARK)
        .with_devtools(false)
        .with_general_autofill_enabled(false)
        .with_default_context_menus(false)
        .with_browser_extensions_enabled(false)
        .with_browser_accelerator_keys(false)
        // Northstar's pages ask for the microphone (voice) and for nothing else that Windows guards.
        .with_permission_handler(|kind| if matches!(kind, PermissionKind::Microphone) { PermissionResponse::Allow } else { PermissionResponse::Deny })
        .with_navigation_handler(move |url| {
            if inside(&url, &stays) { return true; }
            hand_to_the_browser(&url);
            false
        })
        .with_new_window_req_handler(move |url, _| {
            if inside(&url, &ours) { let _ = opener.send_event(Wake::Open(url)); } else { hand_to_the_browser(&url); }
            NewWindowResponse::Deny
        })
        .with_on_page_load_handler(move |event, _| if matches!(event, PageLoadEvent::Finished) { let _ = shower.send_event(Wake::Show); })
}

/// Made hidden: it is shown when its page is there. The title bar is dark whatever Windows is set to, because Northstar is always dark.
fn frame(target: &EventLoopWindowTarget<Wake>, icon: Option<Icon>, size: (f64, f64)) -> Result<Window, String> {
    WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(size.0, size.1)).with_min_inner_size(LogicalSize::new(420.0, 320.0)).with_visible(false).with_theme(Some(Theme::Dark))
        .with_window_icon(icon.clone()).with_taskbar_icon(icon).build(target).map_err(|e| format!("Windows gave Northstar no window: {e}"))
}
fn page(window: &Window, builder: WebViewBuilder, origin: &str, env: &ICoreWebView2Environment, wake: &EventLoopProxy<Wake>) -> Result<WebView, String> {
    let view = dressed(builder, origin, env, wake).build(window).map_err(|e| format!("Northstar's window could not show its page: {e}"))?;
    harden(&view).map_err(|e| format!("Northstar's window could not be closed off as it has to be, so it stays shut: {e}"))?;
    Ok(view)
}
/// In order, so that nothing of the engine stays behind.
fn close(view: &WebView) { unsafe { let _ = view.controller().Close(); } }

/// Opens the window and stays until it is closed.
pub fn open(ask: &Ask) -> Result<(), String> {
    let origin = origin(ask.port);
    std::fs::create_dir_all(&ask.data).map_err(|e| format!("{}: {e}", ask.data.display()))?;
    let event_loop = EventLoopBuilder::<Wake>::with_user_event().build();
    let wake = event_loop.create_proxy();
    let icon = Icon::from_resource(1, None).ok(); // the star, which the program carries (build.rs)
    let window = frame(&event_loop, icon.clone(), (1280.0, 800.0))?;
    let env = surroundings_patiently(&ask.data)?;
    // The key goes with the first request and nowhere else: the door answers it with a cookie that no script can read.
    let mut headers = HeaderMap::new();
    if let Some(v) = key(&ask.root).and_then(|k| HeaderValue::from_str(&k).ok()) { headers.insert(crate::access::WINDOW_KEY, v); }
    let first = page(&window, WebViewBuilder::new().with_url_and_headers(format!("{origin}/"), headers), &origin, &env, &wake)?;
    crate::log::line(&format!("window: open at {origin}"));
    // A page that never finishes loading must not leave the person without a window.
    let late = wake.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(4)); let _ = late.send_event(Wake::Show); });

    let main = window.id();
    let mut open: Vec<(Window, WebView)> = vec![(window, first)];
    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Wake::Show) => for (w, _) in &open { if !w.is_visible() { w.set_visible(true); } },
            Event::UserEvent(Wake::Open(url)) => match frame(target, icon.clone(), (900.0, 700.0)).and_then(|w| { let v = page(&w, WebViewBuilder::new().with_url(&url), &origin, &env, &wake)?; Ok((w, v)) }) {
                Ok(pair) => open.push(pair),
                Err(e) => crate::log::line(&format!("window: a second window did not open: {e}")),
            },
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } if window_id == main => {
                for (_, v) in open.drain(..) { close(&v); }
                crate::log::line("window: closed");
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                if let Some(i) = open.iter().position(|(w, _)| w.id() == window_id) { let (_, v) = open.remove(i); close(&v); }
            }
            _ => {}
        }
    })
}

// NoCarrier: the window around ui/. Everything about mail is in core/; this opens and saves files, and passes calls on.
// The window shows text strangers wrote, so it is never told a path it could use, and can ask for nothing but what is here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ftp;
mod web;

use nocarrier_core::ftp::{door, Typed, Visit};
use nocarrier_core::line::{self, Given, Shared, Who};
use nocarrier_core::{calls, qwk, store::Store, store::Whose, unzip::MOST_FILE};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};
use tauri::{AppHandle, DragDropEvent, Emitter, LogicalSize, Manager, RunEvent, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Answer<T> = Result<T, String>;

/// How packets and replies end. Both ways, as boards write them large and Linux minds the difference.
const PACKETS: &[&str] = &[
    "qwk", "qw0", "qw1", "qw2", "qw3", "qw4", "qw5", "qw6", "qw7", "qw8", "qw9", "zip", "QWK", "QW0", "QW1", "QW2", "QW3", "QW4", "QW5", "QW6", "QW7", "QW8",
    "QW9", "ZIP",
];
const REPLIES: &[&str] = &["rep", "REP"];

/// The store, or why it could not be opened.
struct Mail(Mutex<Answer<Store>>);

impl Mail {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> nocarrier_core::Result<T>) -> Answer<T> {
        let mut store: MutexGuard<Answer<Store>> = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let store = store.as_mut().map_err(|why| why.clone())?;
        work(store).map_err(|e| e.0)
    }
}

impl Shared for Mail {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> nocarrier_core::Result<T>) -> nocarrier_core::Result<T> {
        Mail::with(self, work).map_err(nocarrier_core::Error)
    }
}

// ---- packets in ---------------------------------------------------------------------------------------------

fn read(file: &Path) -> Answer<Vec<u8>> {
    let failed = |e: std::io::Error| format!("That file cannot be read: {e}");
    let mut data = Vec::new();
    std::fs::File::open(file).map_err(failed)?.take(MOST_FILE + 1).read_to_end(&mut data).map_err(failed)?;
    Ok(data)
}

fn take(app: &AppHandle, name: &str, file: &Path) -> Answer<Value> {
    let packet = qwk::open(&read(file)?).map_err(|e| e.0)?;
    app.state::<Mail>().with(|store| Ok(calls::came(store, name, packet)))
}

/// Takes each file, and says for the window what became of it.
fn take_all(app: &AppHandle, files: &[PathBuf]) -> Vec<Value> {
    let _ = app.state::<Mail>().with(Store::opening);                // if that goes wrong, so does each file, and the window hears why
    files
        .iter()
        .map(|file| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            take(app, &name, file).unwrap_or_else(|why| json!({ "file": name, "wrong": why }))
        })
        .collect()
}

/// Packets that came without the window asking: dropped on it, or opened from the desktop.
fn arrived(app: &AppHandle, files: Vec<PathBuf>) {
    if files.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = app.emit("packets", take_all(&app, &files));
    });
}

fn named(args: impl Iterator<Item = OsString>, folder: &Path) -> Vec<PathBuf> {
    args.skip(1).filter(|a| !a.to_string_lossy().starts_with('-')).map(|a| folder.join(a)).collect()
}

/// The packets NoCarrier was started with.
#[tauri::command(async)]
fn first_packets(app: AppHandle) -> Vec<Value> {
    take_all(&app, &named(std::env::args_os(), &std::env::current_dir().unwrap_or_default()))
}

#[tauri::command(async)]
fn open_packets(app: AppHandle, window: WebviewWindow) -> Vec<Value> {
    let chosen = app.dialog().file().set_parent(&window).set_title("Open packets").add_filter("Mail packets", PACKETS).add_filter("All files", &["*"]).blocking_pick_files();
    let files: Vec<PathBuf> = chosen.unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect();
    take_all(&app, &files)
}

// ---- replies out --------------------------------------------------------------------------------------------

/// Writes beside the file first, then puts it in place, so a failed save never leaves half a file.
fn put(target: &Path, data: &[u8]) -> std::io::Result<()> {
    let temp = target.with_extension("nocarrier-saving");
    let written = std::fs::File::create(&temp).and_then(|mut f| f.write_all(data).and_then(|_| f.sync_all())).and_then(|_| std::fs::rename(&temp, target));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// Asks where, and saves a board's outbox there as its file of replies. Null when the member changed their mind.
#[tauri::command(async)]
fn save_replies(app: AppHandle, window: WebviewWindow, board: i64, now: String) -> Answer<Value> {
    let mail = app.state::<Mail>();
    let (packed, last) = mail.with(|store| Ok((store.pack(board)?, store.setting("replies_folder")?)))?;
    let mut ask = app.dialog().file().set_parent(&window).set_title("Save replies").set_file_name(&packed.name).add_filter("QWK replies", REPLIES);
    if let Some(folder) = last.map(PathBuf::from).filter(|f| f.is_dir()).or_else(|| app.path().document_dir().ok()) {
        ask = ask.set_directory(folder);
    }
    let Some(file) = ask.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(Value::Null) };
    put(&file, &packed.data).map_err(|e| format!("The replies were not saved: {e}"))?;
    let folder = file.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
    mail.with(|store| {
        store.saved(board, &packed.letters, &file.to_string_lossy(), &now)?;
        store.set("replies_folder", &folder)
    })?;
    Ok(json!({ "file": file.file_name().unwrap_or_default().to_string_lossy(), "folder": folder, "letters": packed.letters }))
}

/// Asks where, and saves a message there as text. Gives the file's name, or null when the member changed their mind.
#[tauri::command(async)]
fn save_text(app: AppHandle, window: WebviewWindow, id: i64) -> Answer<Option<String>> {
    let (name, text) = app.state::<Mail>().with(|store| store.as_text(id))?;
    let ask = app.dialog().file().set_parent(&window).set_title("Save as text").set_file_name(name).add_filter("Text", &["txt"]);
    let Some(file) = ask.blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    put(&file, text.as_bytes()).map_err(|e| format!("The message was not saved: {e}"))?;
    Ok(Some(file.file_name().unwrap_or_default().to_string_lossy().into_owned()))
}

/// The folder a board's last file of replies is in, with that file marked.
#[tauri::command(async)]
fn show_replies(app: AppHandle, board: i64) -> Answer<()> {
    let file = app.state::<Mail>().with(|store| store.replies_file(board))?;
    app.opener().reveal_item_in_dir(file).map_err(|_| "That file is not there now".into())
}

// ---- the line to a board ------------------------------------------------------------------------------------

/// What there is to call a board with. `asked` and `visit` are the boards the member was last asked about, one that runs Reframe and one
/// by FTP, and `busy` is held while one is called.
#[derive(Default)]
struct Phone {
    web: web::Web,
    wires: ftp::Wires,
    keys: web::Safe,
    asked: Mutex<Option<(Given, Who)>>,
    visit: Mutex<Visit>,
    busy: Mutex<()>,
}

/// Does something that waits for a board, on a thread that may wait. One at a time.
async fn on_the_phone<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&AppHandle, &Phone) -> nocarrier_core::Result<T> + Send + 'static) -> Answer<T> {
    let run = move || {
        let phone = app.state::<Phone>();
        let _busy = match phone.busy.try_lock() {
            Err(TryLockError::WouldBlock) => return Err("NoCarrier is on the line already. Wait until that is over, or hang up".into()),
            busy => busy,
        };
        phone.web.ready();
        phone.wires.ready();
        work(&app, &phone).map_err(|e| e.0)
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())?
}

/// Takes the line of text from a board's Connect a program page, and says whose it is. Nothing is connected yet.
#[tauri::command]
async fn ask_who(app: AppHandle, text: String) -> Answer<Value> {
    on_the_phone(app, move |app, phone| {
        let (given, who, alike) = line::ask_who(&phone.web, &*app.state::<Mail>(), &text)?;
        let said = json!({ "host": given.host, "plain": given.plain, "who": who, "board": who.board(), "alike": alike, "computer": web::computer() });
        *phone.asked.lock().unwrap_or_else(|e| e.into_inner()) = Some((given, who));
        Ok(said)
    })
    .await
}

/// Connects the board the member was last asked about.
#[tauri::command]
async fn connect(app: AppHandle, whose: Option<Whose>) -> Answer<Value> {
    on_the_phone(app, move |app, phone| {
        let asked = phone.asked.lock().unwrap_or_else(|e| e.into_inner()).take();
        let (given, who) = asked.ok_or_else(|| nocarrier_core::Error("Paste the line from the board again".into()))?;
        let (board, kept) = line::join(&phone.web, &*app.state::<Mail>(), &phone.keys, (&given, &who), &web::computer(), whose)?;
        Ok(json!({ "board": board, "kept": kept }))
    })
    .await
}

/// Tries the door of a board by FTP. Gives what the member must say yes to first, or the board. Nothing is connected yet.
#[tauri::command]
async fn ask_ftp(app: AppHandle, typed: Typed, yes: String) -> Answer<Value> {
    on_the_phone(app, move |app, phone| {
        let door = door(&typed)?;
        phone.visit.lock().unwrap_or_else(|e| e.into_inner()).knock(&phone.wires, &*app.state::<Mail>(), door, &yes)
    })
    .await
}

/// Takes the short name of its packets, from the member when the board does not show it.
#[tauri::command(async)]
fn name_ftp(app: AppHandle, code: String) -> Answer<Value> {
    let phone = app.state::<Phone>();
    let mut visit = phone.visit.lock().unwrap_or_else(|e| e.into_inner());
    visit.called(&*app.state::<Mail>(), &code).map_err(|e| e.0)
}

/// Connects that board.
#[tauri::command]
async fn connect_ftp(app: AppHandle, whose: Option<Whose>) -> Answer<Value> {
    on_the_phone(app, move |app, phone| {
        let (board, kept) = phone.visit.lock().unwrap_or_else(|e| e.into_inner()).join(&phone.web, &*app.state::<Mail>(), &phone.keys, whose)?;
        Ok(json!({ "board": board, "kept": kept }))
    })
    .await
}

/// Calls a board: what is in the outbox goes, and what is new comes.
#[tauri::command]
async fn call_board(app: AppHandle, board: i64, now: String) -> Answer<Value> {
    on_the_phone(app, move |app, phone| {
        let tell = |text: String| {
            let _ = app.emit("line", text);
        };
        Ok(json!(line::ring(&phone.web, &phone.wires, &*app.state::<Mail>(), &phone.keys, board, &now, &tell)?))
    })
    .await
}

#[tauri::command(async)]
fn hang_up(app: AppHandle) {
    app.state::<Phone>().web.hang_up();
    app.state::<Phone>().wires.hang_up();
}

/// Disconnects a board. False when the board could not be told.
#[tauri::command]
async fn disconnect(app: AppHandle, board: i64) -> Answer<bool> {
    on_the_phone(app, move |app, phone| line::part(&phone.web, &*app.state::<Mail>(), &phone.keys, board)).await
}

// ---- the rest -----------------------------------------------------------------------------------------------

#[tauri::command(async)]
fn call(app: AppHandle, name: String, args: Value) -> Answer<Value> {
    app.state::<Mail>().with(|store| calls::call(store, &name, args))
}

/// How large 100% is: a tenth more than a browser draws it, which most screens of today need.
const WHOLE: f64 = 1.1;

/// How much larger the smallest size of the window is to be, until that is done.
#[derive(Default)]
struct Smallest(Mutex<Option<f64>>);

/// Draws all of the window larger or smaller. The smallest it can be made grows with it, so that everything still has room.
#[tauri::command]
fn size(window: WebviewWindow, percent: u32) -> Answer<()> {
    let by = WHOLE * f64::from(percent.clamp(50, 200)) / 100.0;
    window.set_zoom(by).map_err(|e| e.to_string())?;
    *window.state::<Smallest>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(by);
    keep_smallest(&window);
    Ok(())
}

/// Sets the smallest size that waits. Not while the window fills the screen: setting it would shrink that one back.
fn keep_smallest(window: &WebviewWindow) {
    if window.is_maximized().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return;
    }
    let waits = window.state::<Smallest>().0.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(by) = waits {
        let _ = window.set_min_size(Some(LogicalSize::new(720.0 * by, 480.0 * by)));
    }
}

/// Opens a web address from a message in the member's browser, after the window has asked them.
#[tauri::command]
fn open_address(app: AppHandle, address: String) -> Answer<()> {
    let url = tauri::Url::parse(&address).map_err(|_| "That is not a web address")?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Only web addresses can be opened".into());
    }
    app.opener().open_url(url.as_str(), None::<&str>).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, folder| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            arrived(app, named(args.into_iter().map(OsString::from), Path::new(&folder)));
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let folder = app.path().app_local_data_dir()?;
            let store = std::fs::create_dir_all(&folder).map_err(|e| format!("NoCarrier cannot keep messages in {}: {e}", folder.display()));
            app.manage(Phone::default());
            app.manage(Smallest::default());
            app.manage(Mail(Mutex::new(store.and_then(|_| Store::open(&folder.join("nocarrier.sqlite3")).map_err(|e| e.0)))));
            // made here and not from tauri.conf.json (which describes it), so the store is there before the window asks for it
            let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?;
            window.browser_accelerator_keys(false).build()?;             // F5 would load the page again, over a letter being written
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => arrived(window.app_handle(), paths.clone()),
            WindowEvent::Resized(_) => window.get_webview_window("main").iter().for_each(keep_smallest),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![call, first_packets, open_packets, save_replies, save_text, show_replies, open_address, size, ask_who, connect, ask_ftp, name_ftp, connect_ftp, call_board, hang_up, disconnect])
        .build(tauri::generate_context!())
        .expect("NoCarrier could not start")
        .run(|app, event| {
            // closed properly, so everything is in the one file and nothing in those beside it
            if let RunEvent::Exit = event {
                *app.state::<Mail>().0.lock().unwrap_or_else(|e| e.into_inner()) = Err("NoCarrier is closing".into());
            }
        });
}

//! OpenRanking desktop app.
//! Built-in AI: downloads one GGUF model on first use and runs llama.cpp's
//! `llama-server` (shipped in the `engine/` resource folder) in the background.

use futures_util::StreamExt;
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Instant,
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

const MODEL_URL: &str = "https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/main/Qwen3-4B-Instruct-2507-Q4_K_M.gguf";
const MODEL_FILE: &str = "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";
const MODEL_NAME: &str = "Qwen3 4B Instruct";
const PORT: u16 = 39281;

#[cfg(windows)]
const SERVER_EXE: &str = "llama-server.exe";
#[cfg(not(windows))]
const SERVER_EXE: &str = "llama-server";

struct Engine(Mutex<Option<Child>>);

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let d = app.path().app_data_dir().map_err(err)?;
    fs::create_dir_all(&d).map_err(err)?;
    Ok(d)
}

fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("models").join(MODEL_FILE))
}

/// Folder that holds llama-server and its libraries.
/// On Linux/macOS the bundled copy may be read-only (AppImage) or lack the
/// executable bit, so it is copied once into the app data folder.
fn engine_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let bundled = app.path().resource_dir().map_err(err)?.join("engine");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dst = data_dir(app)?
            .join("engine")
            .join(env!("CARGO_PKG_VERSION"));
        if !dst.join(SERVER_EXE).exists() {
            fs::create_dir_all(&dst).map_err(err)?;
            // Libraries first, the server last: a half copy is never mistaken for a full one.
            let mut files: Vec<_> = fs::read_dir(&bundled)
                .map_err(|e| format!("AI engine folder missing ({}): {e}", bundled.display()))?
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .collect();
            files.sort_by_key(|e| e.file_name() == SERVER_EXE);
            for f in files {
                let to = dst.join(f.file_name());
                fs::copy(f.path(), &to).map_err(err)?;
                fs::set_permissions(&to, fs::Permissions::from_mode(0o755)).map_err(err)?;
            }
        }
        return Ok(dst);
    }
    #[allow(unreachable_code)]
    Ok(bundled)
}

#[derive(Serialize)]
struct Status {
    model_ready: bool,
    engine_running: bool,
    model_name: &'static str,
    port: u16,
}

fn running(state: &State<Engine>) -> bool {
    let mut g = state.0.lock().unwrap();
    match g.as_mut() {
        Some(c) => matches!(c.try_wait(), Ok(None)),
        None => false,
    }
}

#[tauri::command]
fn ai_status(app: AppHandle, state: State<Engine>) -> Result<Status, String> {
    Ok(Status {
        model_ready: model_path(&app)?.exists(),
        engine_running: running(&state),
        model_name: MODEL_NAME,
        port: PORT,
    })
}

/// Download the model with progress events ("model-progress": [done, total]).
/// Resumes a broken download from the .part file.
#[tauri::command]
async fn download_model(app: AppHandle) -> Result<(), String> {
    let path = model_path(&app)?;
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
    let part = path.with_extension("gguf.part");
    let mut start = part.metadata().map(|m| m.len()).unwrap_or(0);

    let client = reqwest::Client::new();
    let mut req = client.get(MODEL_URL);
    if start > 0 {
        req = req.header("Range", format!("bytes={start}-"));
    }
    let res = req.send().await.map_err(|e| format!("Download failed: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Download failed: server said {}", res.status()));
    }
    if res.status().as_u16() != 206 {
        start = 0; // server ignored the resume request
    }
    let total = res.content_length().map(|l| l + start);

    let mut file = if start > 0 {
        fs::OpenOptions::new().append(true).open(&part).map_err(err)?
    } else {
        fs::File::create(&part).map_err(err)?
    };
    let mut done = start;
    let mut last = Instant::now();
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Download stopped: {e}. Press Download again to continue."))?;
        file.write_all(&chunk).map_err(err)?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 250 {
            let _ = app.emit("model-progress", (done, total));
            last = Instant::now();
        }
    }
    file.flush().map_err(err)?;
    drop(file);
    if let Some(t) = total {
        if done < t {
            return Err("Download was cut short. Press Download again to continue.".into());
        }
    }
    fs::rename(&part, &path).map_err(err)?;
    let _ = app.emit("model-progress", (done, total));
    Ok(())
}

/// Start llama-server in the background (no window). Safe to call many times.
#[tauri::command]
fn start_engine(app: AppHandle, state: State<Engine>) -> Result<(), String> {
    if running(&state) {
        return Ok(());
    }
    let model = model_path(&app)?;
    if !model.exists() {
        return Err("The AI model is not downloaded yet.".into());
    }
    let dir = engine_dir(&app)?;
    let exe = dir.join(SERVER_EXE);
    if !exe.exists() {
        return Err(format!("AI engine not found at {}", exe.display()));
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1).max(1))
        .unwrap_or(4);
    let log = fs::File::create(data_dir(&app)?.join("engine.log")).map_err(err)?;

    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model)
        .args(["--host", "127.0.0.1", "--port", &PORT.to_string()])
        .args(["-c", "4096", "-t", &threads.to_string()])
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(err)?)
        .stderr(log);
    #[cfg(target_os = "linux")]
    cmd.env("LD_LIBRARY_PATH", &dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = cmd.spawn().map_err(|e| format!("Could not start the AI engine: {e}"))?;
    *state.0.lock().unwrap() = Some(child);
    Ok(())
}

/// Last lines of the engine log, to show when something goes wrong.
#[tauri::command]
fn engine_log(app: AppHandle) -> Result<String, String> {
    let t = fs::read_to_string(data_dir(&app)?.join("engine.log")).unwrap_or_default();
    let lines: Vec<&str> = t.lines().collect();
    Ok(lines[lines.len().saturating_sub(15)..].join("\n"))
}

/// Delete the downloaded model (frees 2.5 GB).
#[tauri::command]
fn remove_model(app: AppHandle, state: State<Engine>) -> Result<(), String> {
    if let Some(mut c) = state.0.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    let p = model_path(&app)?;
    let _ = fs::remove_file(p.with_extension("gguf.part"));
    if p.exists() {
        fs::remove_file(p).map_err(err)?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // HTTP from Rust side: no CORS, so local servers work without extra setup.
        .plugin(tauri_plugin_http::init())
        .manage(Engine(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            ai_status,
            download_model,
            start_engine,
            engine_log,
            remove_model
        ])
        .build(tauri::generate_context!())
        .expect("error while building OpenRanking")
        .run(|app, event| {
            // Stop the AI engine when the app closes.
            if let RunEvent::Exit = event {
                if let Some(mut c) = app.state::<Engine>().0.lock().unwrap().take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
        });
}

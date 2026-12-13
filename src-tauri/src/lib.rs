#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // HTTP from Rust side: no CORS, so Ollama works without OLLAMA_ORIGINS.
        .plugin(tauri_plugin_http::init())
        .run(tauri::generate_context!())
        .expect("error while running OpenRanking");
}

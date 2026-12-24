fn main() {
    let commands = tauri_build::AppManifest::new().commands(&["shape", "remind"]);
    if let Err(cause) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
    {
        panic!("{cause:#}");
    }
}

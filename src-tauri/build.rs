fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Only these commands exist for the UI. capabilities/main.json must allow
    // each one by name; there is no file-system access to allow.
    let commands = tauri_build::AppManifest::new().commands(&[
        "show",
        "start",
        "plan",
        "plan_rows",
        "execute",
        "pause",
        "cancel",
        "undo",
        "history",
        "run_summary",
        "run_rows",
        "keep_together",
        "save_settings",
        "try_structure",
        "save_structure",
        "delete_structure",
    ]);
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows.manifest"));
    let attributes = tauri_build::Attributes::new()
        .app_manifest(commands)
        .windows_attributes(windows);
    tauri_build::try_build(attributes)?;
    Ok(())
}

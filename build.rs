const COMMANDS: &[&str] = &["list_apis", "best_plans", "search_plans", "provider"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}

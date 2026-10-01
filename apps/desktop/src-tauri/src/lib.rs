mod commands;
mod links;
mod mock;
mod model;
mod notion;
mod store;
mod task_model;
mod task_query;
mod task_write;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    commands::build(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("error while running Notion Project Cards");
}

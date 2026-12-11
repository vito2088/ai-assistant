mod text;
mod workspace;

pub(crate) use workspace::{open as read_workspace, Workspace};

async fn work<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn code_editor_open_folder(path: String) -> Result<workspace::Workspace, String> {
    work(move || workspace::open(&path)).await
}

#[tauri::command]
pub(crate) async fn code_editor_list(
    root: String,
    path: String,
) -> Result<Vec<workspace::Entry>, String> {
    work(move || workspace::entries(&workspace::root(&root)?, &path)).await
}

#[tauri::command]
pub(crate) async fn code_editor_read(root: String, path: String) -> Result<text::Document, String> {
    work(move || text::read(&workspace::existing(&workspace::root(&root)?, &path)?)).await
}

#[tauri::command]
pub(crate) async fn code_editor_create(root: String, path: String) -> Result<String, String> {
    work(move || workspace::create_file(&workspace::root(&root)?, &path)).await
}

#[tauri::command]
pub(crate) async fn code_editor_save(
    root: String,
    path: String,
    text: String,
    version: String,
    ending: text::Ending,
) -> Result<String, String> {
    work(move || {
        text::save(
            &workspace::existing(&workspace::root(&root)?, &path)?,
            &text,
            &version,
            ending,
        )
    })
    .await
}

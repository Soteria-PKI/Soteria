//! Print dialog for "Save as PDF" (SS-259). A webview on macOS ignores
//! `window.print()` of a page, so frontend calls this command first.

use tauri::WebviewWindow;

/// Opens system print dialog of `window`. A user saves a PDF there.
#[tauri::command]
pub(crate) fn print_window(window: WebviewWindow) -> Result<(), String> {
  window.print().map_err(|error| error.to_string())
}

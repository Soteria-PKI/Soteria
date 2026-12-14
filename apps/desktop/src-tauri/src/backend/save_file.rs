//! Text files that a user saves with a "Save as" dialog, for example a CSV
//! export (SS-259). Rust opens dialog, so frontend needs no dialog package
//! and no dialog permission, and it cannot write to a path of its own.

use std::fs;
use std::path::Path;
use tauri::WebviewWindow;
use tauri_plugin_dialog::DialogExt;

/// Opens a "Save as" dialog with `file_name` as suggested name, then writes
/// `contents` (UTF-8, as is) to chosen path. Returns that path, or `None`
/// when user cancels. Extension of `file_name` (for example `csv`) is
/// dialog filter.
// Async: a blocking dialog must not run on main thread.
#[tauri::command(async)]
pub(crate) fn save_text_file(
  window: WebviewWindow,
  file_name: String,
  contents: String,
) -> Result<Option<String>, String> {
  let mut dialog = window
    .dialog()
    .file()
    .set_parent(&window)
    .set_file_name(&file_name);
  if let Some(extension) = extension(&file_name) {
    dialog = dialog.add_filter(extension.to_uppercase(), &[extension]);
  }
  let chosen = match dialog.blocking_save_file() {
    Some(chosen) => chosen,
    None => return Ok(None),
  };
  let path = chosen.into_path().map_err(|error| error.to_string())?;
  write_text(&path, &contents)?;
  Ok(Some(path.display().to_string()))
}

fn extension(file_name: &str) -> Option<&str> {
  Path::new(file_name)
    .extension()
    .and_then(|extension| extension.to_str())
    .filter(|extension| !extension.is_empty())
}

/// Writes `contents` to `path`, and replaces a file that is there.
pub(crate) fn write_text(path: &Path, contents: &str) -> Result<(), String> {
  fs::write(path, contents).map_err(|error| format!("Cannot save {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Folder for one test, empty at start.
  fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("soteria-save-file-{name}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
  }

  #[test]
  fn writes_bom_and_accents_as_is() {
    let path = folder("bom").join("PO-1 differences.csv");
    let csv = "\u{feff}Item,SKU\r\n\"Pâte, 1 L\",É-1\r\n";
    write_text(&path, csv).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    assert_eq!(fs::read_to_string(&path).unwrap(), csv);

    // A second save replaces file.
    write_text(&path, "new").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
  }

  #[test]
  fn refuses_missing_folder() {
    let path = folder("missing").join("no-folder").join("a.csv");
    assert!(write_text(&path, "x").is_err());
  }

  #[test]
  fn extension_gives_filter() {
    assert_eq!(extension("PO-1 differences.csv"), Some("csv"));
    assert_eq!(extension("notes"), None);
    assert_eq!(extension("odd."), None);
  }
}

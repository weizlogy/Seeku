mod searcher;
mod windows_search;
mod windows_shell;

use anyhow::anyhow;
use tauri::{menu::{Menu, MenuItem}, App, AppHandle, Emitter, Manager, Result, State, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
// グローバルショートカットの状態を表す型を読み込みます。
use tauri_plugin_log::{Target, TargetKind};
use std::sync::{Arc, Mutex}; // AppState を Tauri に管理させるために使用します。
use std::fs;
use std::path::PathBuf;

pub mod history_manager;

const SETTINGS_FILE_NAME: &str = "seeku-settings.json";

/// 現在登録されている表示/非表示ショートカットを保持する状態です。
/// None はまだこのアプリがショートカットを登録していないことを表します。
struct ToggleShortcut(Mutex<Option<String>>);

impl Default for ToggleShortcut {
  fn default() -> Self {
    Self(Mutex::new(None))
  }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  // searcher モジュールから AppState を読み込みます。
  use searcher::AppState;
  let app_state = Arc::new(Mutex::new(AppState::default()));
  tauri::Builder::default()
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .targets([Target::new(TargetKind::Stdout), Target::new(TargetKind::Webview)])
            .build(),
        )?;
      }
      create_menu(app)?;
      Ok(())
    })
    .manage(app_state) // AppState を Tauri に管理させます。
    .manage(ToggleShortcut::default()) // 現在のショートカットを管理します。
    .invoke_handler(tauri::generate_handler![
      load_window_settings,
      save_window_settings,
      // search_files, // 以前使用していたコマンドです。
      open_path,
      open_path_as_admin,
      searcher::perform_search,
      searcher::get_search_results_slice,
      searcher::get_icon_for_path,
      load_search_history_cmd,
      save_search_history_cmd,
      load_run_history_cmd,
      save_run_history_cmd,
      set_toggle_shortcut
    ])
    // メニューのイベントを処理します。
    .on_menu_event(|app, event| {
      // 押されたメニューを判定します。
      // "main" ウィンドウを先に取得します。
      let window = app.get_webview_window("main").unwrap();
      match event.id().as_ref() {
        "quit" => {
          app.exit(0);
        }
        "open" => {
          let _ = window.show();
          let _ = window.unminimize();
          let _ = window.set_focus();
        }
        _ => {} // その他のメニューでは何もしません。
      }
    })
    .plugin(tauri_plugin_fs::init())
    .plugin(
      tauri_plugin_global_shortcut::Builder::new()
          // 起動時にここでショートカットを登録すると、他のプロセスが既に
          // 同じキーを押さえている場合にプラグインの初期化自体が失敗するため、
          // 登録はフロントエンドからの set_toggle_shortcut コマンドで行います。
          .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
              let _ = app.emit("toggle-window", "triggered");
            }
          })
          .build()
    )
    .run(tauri::generate_context!())
    .expect("Tauri アプリケーションの実行に失敗しました。");
}

fn create_menu(app: &mut App) -> Result<()> {
  let open_i = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
  let quit_i =
    MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
  let menu = Menu::with_items(app, &[&open_i, &quit_i])?;

  app.tray_by_id("seeku").unwrap().set_menu(Some(menu))?;
  Ok(()) // 正常に終了したことを返します。
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct WindowSettings {
  width: Option<u32>,
  x: Option<i32>,
  y: Option<i32>,
  opacity: Option<f64>,
  display_limit: Option<i32>,
  background_color: Option<String>,
  max_search_history: Option<usize>,
  font_size: Option<u32>,
  font_family: Option<String>,
  font_color: Option<String>,
  shortcut: Option<String>,
}

fn get_settings_path(app_handle: &AppHandle<Wry>) -> Result<PathBuf> {
  let mut path = app_handle.path().app_config_dir()?;
  if !path.exists() {
    fs::create_dir_all(&path)?;
  }
  path.push(SETTINGS_FILE_NAME);
  Ok(path)
}

// この関数は内部用です。tauri::command からは直接呼び出しません。
fn load_window_settings_internal(app_handle: &AppHandle<Wry>) -> Result<WindowSettings> {
  let path = get_settings_path(&app_handle)?;
  if path.exists() {
    let content = fs::read_to_string(path)?;
    let settings: WindowSettings = serde_json::from_str(&content)?;
    Ok(settings)
  } else {
    Ok(WindowSettings::default()) // 設定ファイルがない場合はデフォルト値を返します。
  }
}

#[tauri::command]
fn load_window_settings(app_handle: AppHandle<Wry>) -> Result<WindowSettings> {
  load_window_settings_internal(&app_handle)
}

#[tauri::command]
fn save_window_settings(app_handle: AppHandle<Wry>, settings: WindowSettings) -> Result<()> {
  let path = get_settings_path(&app_handle)?;
  let content = serde_json::to_string_pretty(&settings)?;
  fs::write(path, content)?;
  Ok(())
}

/// ウィンドウの表示/非表示を切り替えるグローバルショートカットを登録し直します。
/// 新しいショートカットの登録に成功してから、古いショートカットを解除します。
#[tauri::command]
fn set_toggle_shortcut(
  app_handle: AppHandle<Wry>,
  shortcut: String,
  current: State<'_, ToggleShortcut>,
) -> Result<()> {
  let new_shortcut = shortcut.trim().to_lowercase();
  if new_shortcut.is_empty() {
    return Err(tauri::Error::Anyhow(anyhow!("ショートカットが指定されていません。")));
  }

  let mut guard = current.inner().0.lock().map_err(|e| tauri::Error::Anyhow(anyhow!(e.to_string())))?;
  if guard.as_deref() == Some(new_shortcut.as_str()) {
    return Ok(()); // 同じショートカットなら登録し直す必要はありません。
  }

  let global_shortcut = app_handle.global_shortcut();
  // 登録できなくてもアプリ起動自体は継続できるよう、エラーは呼び出し元に返します。
  global_shortcut
    .register(new_shortcut.as_str())
    .map_err(|e| tauri::Error::Anyhow(anyhow!(e.to_string())))?;

  if let Some(old_shortcut) = guard.as_deref() {
    if let Err(e) = global_shortcut.unregister(old_shortcut) {
      // 登録の解除に失敗しても新しいショートカットは有効なので、警告のみ記録します。
      log::warn!("以前のショートカット「{}」の解除に失敗しました: {}", old_shortcut, e);
    }
  }
  *guard = Some(new_shortcut);
  Ok(())
}

#[tauri::command]
fn open_path(path: String) -> Result<()> {
  windows_shell::open(&path)
    .map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

#[tauri::command]
fn open_path_as_admin(path: String) -> Result<()> {
  windows_shell::run_as_admin(&path)
    .map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

// 履歴関連のコマンドです。
// これらのコマンドは history_manager の関数を呼び出すラッパーです。
#[tauri::command]
fn load_search_history_cmd(app_handle: AppHandle<Wry>) -> tauri::Result<Vec<String>> {
    history_manager::load_search_history(&app_handle).map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

#[tauri::command]
fn save_search_history_cmd(app_handle: AppHandle<Wry>, history: Vec<String>) -> tauri::Result<()> {
    history_manager::save_search_history(&app_handle, history).map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

#[tauri::command]
fn load_run_history_cmd(app_handle: AppHandle<Wry>) -> tauri::Result<Vec<String>> {
    history_manager::load_run_history(&app_handle).map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

#[tauri::command]
fn save_run_history_cmd(app_handle: AppHandle<Wry>, history: Vec<String>) -> tauri::Result<()> {
    history_manager::save_run_history(&app_handle, history).map_err(|e| tauri::Error::Anyhow(anyhow!(e)))
}

mod searcher;
mod windows_search;

use anyhow::anyhow;
use tauri::{menu::{Menu, MenuItem}, App, AppHandle, Emitter, Manager, Result, Wry}; use tauri_plugin_global_shortcut::{ShortcutState};
// グローバルショートカットの状態を表す型を読み込みます。
use tauri_plugin_log::{Target, TargetKind};
use std::sync::{Arc, Mutex}; // AppState を Tauri に管理させるために使用します。
use std::fs;
#[cfg(target_os = "windows")] // Windows の場合のみ使用します。
use std::os::windows::process::CommandExt;
use std::path::PathBuf;

pub mod history_manager;

const SETTINGS_FILE_NAME: &str = "seeku-settings.json";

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
      save_run_history_cmd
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
          .with_shortcuts(["ctrl+alt+space"]).unwrap()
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
struct WindowSettings {
  width: Option<u32>,
  x: Option<i32>,
  y: Option<i32>,
  opacity: Option<f64>,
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

#[tauri::command]
fn open_path(path: String) -> Result<()> {
  use std::process::Command;
  let mut command = Command::new("cmd");
  command.args(&["/C", "start", "", &path]);

  // Windows ではコマンド実行時に新しいコンソールウィンドウを開かないようにします。
  #[cfg(target_os = "windows")]
  command.creation_flags(0x08000000); // CREATE_NO_WINDOW
  command.spawn()
    .map_err(|e| tauri::Error::Anyhow(anyhow!(e.to_string())))?;
  Ok(())
}

#[tauri::command]
fn open_path_as_admin(path: String) -> Result<()> {
  use std::process::Command;
  let mut command = Command::new("powershell");
  command.args(&[
      "-Command",
      &format!("Start-Process -FilePath \"{}\" -Verb RunAs", path.replace("\"", "\\\"")) // パス中のダブルクォートをエスケープします。
    ]);

  // Windows では管理者権限での実行時も新しいコンソールウィンドウを開かないようにします。
  #[cfg(target_os = "windows")]
  command.creation_flags(0x08000000); // CREATE_NO_WINDOW

  let _ = command.output() // .spawn() ではなく .output() を使用しています。
    .map_err(|e| format!("PowerShell の実行に失敗しました: {}", e));
  Ok(())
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

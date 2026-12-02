use std::process::Command;
use tauri::{AppHandle, Manager, Wry};
use std::path::PathBuf;
use std::sync::{Arc, Mutex}; // AppState で使用します。
#[cfg(target_os = "windows")] // Windows の場合のみ使用します。
use std::os::windows::process::CommandExt;

// Svelte 側と型名を揃えた検索結果の型です。
// Clone と Deserialize を実装しています。
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct SearchResult {
  name: String,
  path: String, // 検索結果のパスです。
}

// アプリケーション全体で共有する状態です。
#[derive(Default)] // .default() で初期化できるようにします。
pub struct AppState {
  search_results: Vec<SearchResult>, // すべての検索結果を保存します。
  total_results_count: usize,      // 検索結果の総件数を保存します。
}

#[derive(serde::Serialize, Clone)] // Svelte に返すデータの形式です。
pub struct SearchResultSlice {
  items: Vec<SearchResult>,
  total_count: usize,
}

fn get_script_path(app_handle: &AppHandle<Wry>) -> Result<PathBuf, String> {
  let resource_dir = app_handle
    .path()
    .resource_dir()
    .expect("リソースディレクトリが見つかりませんでした。");

  let script_path = resource_dir.join("powershell").join("search.ps1");

  if script_path.exists() {
    Ok(script_path)
  } else {
    Err(format!(
      "リソースに PowerShell スクリプトが見つかりませんでした。Path: {:?}",
      script_path
    ))
  }
}

// perform_search から呼ばれる内部関数です。
// 返り値は SearchResult のリストです。
fn search_with_powershell_internal(app_handle: &AppHandle<Wry>, query: &str) -> Result<Vec<SearchResult>, String> {
    let ps_script = get_script_path(app_handle)?;
    let ps_script_str = ps_script.to_str().ok_or_else(|| {
        format!("PowerShell スクリプトのパスが無効です。Path: {:?}", ps_script)
    })?;

    let mut command = Command::new("powershell");
    command.args(&["-ExecutionPolicy", "Bypass", "-File", ps_script_str, "-query", query]);

    // Windows ではコマンド実行時に新しいコンソールウィンドウを開かないようにします。
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let output = command.output()
      .map_err(|e| format!("PowerShell の実行に失敗しました: {}", e))?;

    if !output.status.success() {
      let stderr = String::from_utf8_lossy(&output.stderr);
      return Err(format!(
        "PowerShell スクリプトがエラーを返しました。Status: {}, Stderr: {}",
        output.status,
        stderr
      ));
    }

    // PowerShell の出力が UTF-8 でなくても読み取れるようにします。
    let json_string = String::from_utf8_lossy(&output.stdout).into_owned();

    if json_string.trim().is_empty() {
        // PowerShell から出力がない場合は空のリストを返します。
        return Ok(Vec::new());
    }

    // まず配列として解析し、失敗した場合は単一のオブジェクトとして扱います。
    let parsed_values: Vec<serde_json::Value> = match serde_json::from_str(&json_string) {
        Ok(v) => v,
        Err(_) => {
            let single: serde_json::Value = serde_json::from_str(&json_string)
                .map_err(|e| format!("JSON の解析に失敗しました: {}, JSON: {}", e, json_string))?;
            vec![single]
        }
    };
    
    let results = parsed_values.iter().filter_map(|item_value| {
      Some(SearchResult {
        name: item_value.get("Name")?.as_str()?.to_string(),
        path: item_value.get("Path")?.as_str()?.to_string(),
      })
    }).collect();
    Ok(results)
}

// Tauri コマンド: 検索を実行し、最初の N 件と総件数を返します。
#[tauri::command]
pub async fn perform_search(
    app_handle: AppHandle<Wry>, // AppHandle を受け取ります。
    keyword: String,
    initial_count: usize,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<SearchResultSlice, String> {
    if keyword.trim().is_empty() {
        let mut app_state = state.lock().unwrap();
        app_state.search_results = Vec::new();
        app_state.total_results_count = 0;
        return Ok(SearchResultSlice {
            items: Vec::new(),
            total_count: 0,
        });
    }

    // search_with_powershell_internal を呼び出します。
    let all_found_results = search_with_powershell_internal(&app_handle, &keyword)?;

    let total_count = all_found_results.len();
    let items_to_return = all_found_results.iter().take(initial_count).cloned().collect();

    let mut app_state = state.lock().unwrap();
    app_state.search_results = all_found_results;
    app_state.total_results_count = total_count;

    Ok(SearchResultSlice {
        items: items_to_return,
        total_count,
    })
}

// Tauri コマンド: 指定された範囲の検索結果を返します。
#[tauri::command]
pub async fn get_search_results_slice(
    start_index: usize,
    count: usize,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<SearchResultSlice, String> {
    let app_state = state.lock().unwrap();
    let end_index = (start_index + count).min(app_state.total_results_count);
    let items_slice = if start_index >= app_state.total_results_count { Vec::new() } else { app_state.search_results[start_index..end_index].to_vec() };
    Ok(SearchResultSlice { items: items_slice, total_count: app_state.total_results_count })
}

// 指定されたパスがファイルかフォルダかを示す文字列を返します。
// 例: "file", "folder"
#[tauri::command]
pub async fn get_icon_for_path(file_path: String) -> Result<Option<String>, String> {
  use std::fs;
  use std::path::Path;

  let path = Path::new(&file_path);
  match fs::metadata(path) {
    Ok(metadata) => {
      if metadata.is_dir() {
        Ok(Some("folder".to_string()))
      } else if metadata.is_file() {
        Ok(Some("file".to_string()))
      } else {
        // シンボリックリンクなどその他の種類の場合は None を返します。
        // log::info!("パスはファイルでもディレクトリでもありません: {}", file_path);
        Ok(None) // 必要に応じて他の値を返すこともできます。
      }
    }
    Err(e) => {
      // パスが存在しない場合やアクセス権がない場合などです。
      log::warn!("パスのメタデータを取得できませんでした: {}: {}", file_path, e);
      Err(format!("パスのメタデータを取得できませんでした: {}: {}", file_path, e))
    }
  }
}

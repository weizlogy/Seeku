use tauri::{AppHandle, Wry};
use std::sync::{Arc, Mutex}; // AppState で使用します。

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

// Tauri コマンド: 検索を実行し、最初の N 件と総件数を返します。
#[tauri::command]
pub async fn perform_search(
    app_handle: AppHandle<Wry>, // AppHandle を受け取ります。
    keyword: String,
    initial_count: usize,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<SearchResultSlice, String> {
    let _ = &app_handle; // ネイティブ検索ではリソースパスが不要になったため、参照のみ行います。
    if keyword.trim().is_empty() {
        let mut app_state = state.lock().unwrap();
        app_state.search_results = Vec::new();
        app_state.total_results_count = 0;
        return Ok(SearchResultSlice {
            items: Vec::new(),
            total_count: 0,
        });
    }

    // Windows Search をネイティブ (COM/ADO) で検索します。
    // COM はブロッキング呼び出しなので、Tauri の非同期ランタイムを塞がないよう
    // ブロック用スレッドに逃がします。
    let keyword_for_search = keyword.clone();
    let found = tauri::async_runtime::spawn_blocking(move || crate::windows_search::query(&keyword_for_search))
      .await
      .map_err(|e| format!("検索タスクの実行に失敗しました: {}", e))??;
    let all_found_results: Vec<SearchResult> = found
      .into_iter()
      .map(|(name, path)| SearchResult { name, path })
      .collect();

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

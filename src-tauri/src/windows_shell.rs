//! Windows のシェル経由でアイテムを起動するネイティブ実装。
//!
//! PowerShell / cmd.exe を使わず、`ShellExecuteW` で直接起動します。
//! 管理者実行 (`Ctrl + Enter`) では `runas` 動詞で UAC 昇格を要求します。

use windows::core::{w, PCWSTR};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// ユーザーが UAC の確認をキャンセルした場合はエラーにしません。
const ERROR_CANCELLED: isize = 1223;

/// `ShellExecuteW` に渡す動詞です。
#[derive(Clone, Copy)]
enum Verb {
    Open,
    RunAs,
}

impl Verb {
    fn as_pcwstr(self) -> PCWSTR {
        match self {
            Verb::Open => w!("open"),
            Verb::RunAs => w!("runas"),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Verb::Open => "アイテムの起動",
            Verb::RunAs => "管理者権限での起動",
        }
    }
}

/// Windows Search の `System.ItemUrl` に付く `file:` スキームを取り除きます。
fn without_file_scheme(path: &str) -> &str {
    if path.len() >= 5 && path.as_bytes()[..5].eq_ignore_ascii_case(b"file:") {
        &path[5..]
    } else {
        path
    }
}

/// STA スレッド上で `ShellExecuteW` を呼び出します。
/// シェル拡張が COM を使うため、呼び出し前に COM を初期化する必要があります。
fn execute_in_sta(path: &str, verb: Verb) -> Result<(), String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("COM の初期化に失敗しました: {e}"))?;

        let mut wide: Vec<u16> = path.encode_utf16().collect();
        wide.push(0);
        let result = ShellExecuteW(
            None,
            verb.as_pcwstr(),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        CoUninitialize();

        let code = result.0 as isize;
        if code == ERROR_CANCELLED && matches!(verb, Verb::RunAs) {
            // ユーザーが意図的に UAC をキャンセルしたので成功として扱います。
            return Ok(());
        }
        if code <= 32 {
            return Err(format!("{}に失敗しました (コード: {code}): {path}", verb.label()));
        }
        Ok(())
    }
}

/// 指定したパスをシェル経由で起動します。
fn execute(path: &str, verb: Verb) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("起動するパスが指定されていません。".to_string());
    }
    let path = without_file_scheme(path).to_string();
    if path.trim().is_empty() {
        return Err("起動するパスが指定されていません。".to_string());
    }

    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("seeku-shell-execute".to_string())
        .spawn(move || {
            let _ = sender.send(execute_in_sta(&path, verb));
        })
        .map_err(|e| format!("起動スレッドの作成に失敗しました: {e}"))?;
    receiver
        .recv()
        .map_err(|e| format!("起動結果の取得に失敗しました: {e}"))?
}

/// 通常起動 (Enter) 用です。
pub fn open(path: &str) -> Result<(), String> {
    execute(path, Verb::Open)
}

/// 管理者権限での起動 (Ctrl + Enter) 用です。
pub fn run_as_admin(path: &str) -> Result<(), String> {
    execute(path, Verb::RunAs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_path() {
        assert!(open("file:").is_err());
        assert!(run_as_admin("   ").is_err());
    }

    #[test]
    fn returns_error_for_missing_file() {
        // UAC ダイアログを出さずに ShellExecuteW のエラー経路を確認します。
        assert!(open("C:/Seeku-This-File-Should-Not-Exist.exe").is_err());
        assert!(run_as_admin("C:/Seeku-This-File-Should-Not-Exist.exe").is_err());
    }

    #[test]
    fn strips_file_scheme() {
        assert_eq!(without_file_scheme("file:D:/Programs/Seeku"), "D:/Programs/Seeku");
        assert_eq!(without_file_scheme("FILE:D:/Programs/Seeku"), "D:/Programs/Seeku");
        assert_eq!(without_file_scheme("D:/Programs/Seeku"), "D:/Programs/Seeku");
        assert_eq!(without_file_scheme("file:"), "");
    }
}

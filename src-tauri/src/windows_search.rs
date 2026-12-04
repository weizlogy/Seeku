//! Windows Search（SYSTEMINDEX）へのネイティブアクセス。
//!
//! 従来の `powershell/search.ps1` の代わりに、ADO (`ADODB.Connection`) を
//! COM (`IDispatch`) 経由で直接呼び出します。PowerShell プロセスを起動しないため、
//! 実行ポリシーやセキュリティソフトによって PowerShell がブロックされる環境でも動作します。

use std::mem::ManuallyDrop;
use std::ptr;
use std::sync::mpsc;

use windows::core::{BSTR, GUID, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSIDFromProgID, DISPPARAMS, IDispatch,
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, DISPATCH_METHOD, DISPATCH_PROPERTYGET,
};
use windows::Win32::System::Variant::{
    VariantClear, VARIANT, VT_BSTR, VT_BOOL, VT_DISPATCH, VT_I4,
};

/// 接続文字列。`search.ps1` と同じ OLE DB プロバイダを使用します。
const CONNECTION_STRING: &str =
    "Provider=Search.CollatorDSO;Extended Properties='Application=Windows';";
const LOCALE_ID: u32 = 0x0409; // LOCALE_ENGLISH_US (DISPID 名前解決用)

/// VARIANT の所有権を RAII で管理するラッパー。
/// `Drop` で `VariantClear` を呼び、BSTR / IDispatch の参照を解放します。
#[repr(transparent)]
struct Variant(VARIANT);

impl Variant {
    fn empty() -> Self {
        Self(VARIANT::default())
    }

    fn from_str(value: &str) -> Self {
        let mut variant = VARIANT::default();
        unsafe {
            let inner = &mut *variant.Anonymous.Anonymous;
            inner.vt = VT_BSTR;
            ptr::write(
                &mut inner.Anonymous.bstrVal,
                ManuallyDrop::new(BSTR::from(value)),
            );
        }
        Self(variant)
    }

    fn from_i32(value: i32) -> Self {
        let mut variant = VARIANT::default();
        unsafe {
            let inner = &mut *variant.Anonymous.Anonymous;
            inner.vt = VT_I4;
            ptr::write(&mut inner.Anonymous.lVal, value);
        }
        Self(variant)
    }

    fn as_bstr(&self) -> Option<String> {
        unsafe {
            if self.0.Anonymous.Anonymous.vt != VT_BSTR {
                return None;
            }
            let bstr = &self.0.Anonymous.Anonymous.Anonymous.bstrVal;
            String::try_from(&**bstr).ok()
        }
    }

    fn as_bool(&self) -> Option<bool> {
        unsafe {
            if self.0.Anonymous.Anonymous.vt != VT_BOOL {
                return None;
            }
            Some(self.0.Anonymous.Anonymous.Anonymous.boolVal.0 != 0)
        }
    }

    fn as_dispatch(&self) -> Option<IDispatch> {
        unsafe {
            if self.0.Anonymous.Anonymous.vt != VT_DISPATCH {
                return None;
            }
            self.0
                .Anonymous
                .Anonymous
                .Anonymous
                .pdispVal
                .as_ref()
                .cloned()
        }
    }
}

impl Drop for Variant {
    fn drop(&mut self) {
        unsafe {
            let _ = VariantClear(&mut self.0);
        }
    }
}

/// `IDispatch` のメンバ名から DISPID を取得します。
unsafe fn dispid(dispatch: &IDispatch, name: &str) -> Result<i32, String> {
    let mut wide: Vec<u16> = name.encode_utf16().collect();
    wide.push(0);
    let names = [PCWSTR(wide.as_ptr())];
    let iid_null = GUID::zeroed();
    let mut id = 0i32;
    dispatch
        .GetIDsOfNames(&iid_null, names.as_ptr(), 1, LOCALE_ID, &mut id)
        .map_err(|e| format!("DISPID の取得に失敗しました ({name}): {e}"))?;
    Ok(id)
}

/// `IDispatch::Invoke` を呼び出し、戻り値を `Variant` として返します。
/// COM の引数は `rgvarg` 内で逆順に並べる規約ですが、この実装では
/// 各呼び出しの引数が 0 個または 1 個なので並べ替えは不要です。
unsafe fn invoke(
    dispatch: &IDispatch,
    member: i32,
    flags: windows::Win32::System::Com::DISPATCH_FLAGS,
    args: &[Variant],
) -> windows::core::Result<Variant> {
    let params = DISPPARAMS {
        rgvarg: args.as_ptr() as *mut VARIANT,
        rgdispidNamedArgs: ptr::null_mut(),
        cArgs: args.len() as u32,
        cNamedArgs: 0,
    };
    let iid_null = GUID::zeroed();
    let mut result = Variant::empty();
    dispatch.Invoke(
        member,
        &iid_null,
        LOCALE_ID,
        flags,
        &params,
        Some(&mut result.0),
        None,
        None,
    )?;
    Ok(result)
}

/// 検索条件から Windows Search SQL を組み立てます。
fn build_sql(keyword: &str) -> String {
    let escaped = keyword.replace('\'', "''");
    format!(
        "SELECT System.ItemUrl, System.ItemName FROM SYSTEMINDEX \
         WHERE System.ItemName LIKE '%{escaped}%' ORDER BY System.ItemName"
    )
}

/// Windows Search がパスを持たない項目を "file:" として返すため、
/// スキームを除いた残りが空なら開けない結果として除外します。
fn has_usable_path(path: &str) -> bool {
    let without_scheme = if path.len() >= 5 && path.as_bytes()[..5].eq_ignore_ascii_case(b"file:") {
        &path[5..]
    } else {
        path
    };
    !without_scheme.trim().is_empty()
}

/// Fields.Item(index) を呼び出します。
/// ADO のバージョンによって `DISPATCH_METHOD` / `DISPATCH_PROPERTYGET` の
/// どちらで公開されている場合もあるため、両方を試します。
unsafe fn field_at(fields: &IDispatch, item_member: i32, index: i32) -> Result<IDispatch, String> {
    let arg = Variant::from_i32(index);
    let args = [arg];
    let result = match invoke(fields, item_member, DISPATCH_METHOD, &args) {
        Ok(value) => value,
        Err(_) => invoke(fields, item_member, DISPATCH_PROPERTYGET, &args)
            .map_err(|e| format!("フィールドの取得に失敗しました (index={index}): {e}"))?,
    };
    result
        .as_dispatch()
        .ok_or_else(|| format!("フィールドの取得結果が IDispatch ではありません (index={index})"))
}

/// STA スレッド上で ADO を使って検索を実行します。
unsafe fn search_with_ado(keyword: &str) -> Result<Vec<(String, String)>, String> {
    let clsid = CLSIDFromProgID(windows::core::w!("ADODB.Connection"))
        .map_err(|e| format!("ADODB.Connection の CLSID 取得に失敗しました: {e}"))?;
    let connection: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_ALL)
        .map_err(|e| format!("ADODB.Connection の生成に失敗しました: {e}"))?;

    // conn.Open("Provider=Search.CollatorDSO;...")
    let open_member = dispid(&connection, "Open")?;
    let connection_string = Variant::from_str(CONNECTION_STRING);
    invoke(&connection, open_member, DISPATCH_METHOD, &[connection_string])
        .map_err(|e| format!("Windows Search への接続に失敗しました: {e}"))?;

    // rs = conn.Execute(sql)
    let execute_member = dispid(&connection, "Execute")?;
    let sql = build_sql(keyword);
    let sql_argument = Variant::from_str(&sql);
    let recordset_variant = invoke(&connection, execute_member, DISPATCH_METHOD, &[sql_argument])
        .map_err(|e| format!("検索クエリの実行に失敗しました: {e}"))?;
    let recordset = recordset_variant
        .as_dispatch()
        .ok_or_else(|| "Execute が Recordset を返しませんでした".to_string())?;

    let fields_member = dispid(&recordset, "Fields")?;
    let fields_variant = invoke(&recordset, fields_member, DISPATCH_PROPERTYGET, &[])
        .map_err(|e| format!("Fields の取得に失敗しました: {e}"))?;
    let fields = fields_variant
        .as_dispatch()
        .ok_or_else(|| "Fields が IDispatch ではありません".to_string())?;

    let item_member = dispid(&fields, "Item")?;
    let eof_member = dispid(&recordset, "EOF")?;
    let move_next_member = dispid(&recordset, "MoveNext")?;

    // Field::Value の DISPID は Field インターフェースで共通なので、
    // 最初のフィールドから 1 回だけ取得します。
    let first_field = field_at(&fields, item_member, 0)?;
    let value_member = dispid(&first_field, "Value")?;
    drop(first_field);

    let mut results = Vec::new();
    loop {
        let eof = invoke(&recordset, eof_member, DISPATCH_PROPERTYGET, &[])
            .map_err(|e| format!("EOF の取得に失敗しました: {e}"))?;
        if eof.as_bool().unwrap_or(true) {
            break;
        }

        // SELECT の列順: 0 = System.ItemUrl, 1 = System.ItemName
        let path_field = field_at(&fields, item_member, 0)?;
        let path_value = invoke(&path_field, value_member, DISPATCH_PROPERTYGET, &[])
            .map_err(|e| format!("System.ItemUrl の取得に失敗しました: {e}"))?;
        let path = path_value.as_bstr().unwrap_or_default();

        let name_field = field_at(&fields, item_member, 1)?;
        let name_value = invoke(&name_field, value_member, DISPATCH_PROPERTYGET, &[])
            .map_err(|e| format!("System.ItemName の取得に失敗しました: {e}"))?;
        let name = name_value.as_bstr().unwrap_or_default();

        if has_usable_path(&path) {
            results.push((name, path));
        }

        invoke(&recordset, move_next_member, DISPATCH_METHOD, &[])
            .map_err(|e| format!("MoveNext に失敗しました: {e}"))?;
    }

    Ok(results)
}

/// 専用の STA スレッドで COM を初期化して検索を実行します。
fn search_in_sta(keyword: &str) -> Result<Vec<(String, String)>, String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("COM の初期化に失敗しました: {e}"))?;
        let result = search_with_ado(keyword);
        CoUninitialize();
        result
    }
}

/// キーワードで Windows Search を引き、(name, path) の組を返します。
/// 呼び出し元はブロッキングになる可能性があるため、ブロック用スレッドから呼び出してください。
pub fn query(keyword: &str) -> Result<Vec<(String, String)>, String> {
    let keyword = keyword.to_string();
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("seeku-windows-search".to_string())
        .spawn(move || {
            let _ = sender.send(search_in_sta(&keyword));
        })
        .map_err(|e| format!("検索スレッドの起動に失敗しました: {e}"))?;
    receiver
        .recv()
        .map_err(|e| format!("検索結果の取得に失敗しました: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sql_escapes_single_quotes() {
        assert_eq!(
            build_sql("o'brien"),
            "SELECT System.ItemUrl, System.ItemName FROM SYSTEMINDEX \
             WHERE System.ItemName LIKE '%o''brien%' ORDER BY System.ItemName"
        );
    }

    #[test]
    fn pathless_results_are_filtered() {
        assert!(!has_usable_path("file:"));
        assert!(!has_usable_path("FILE:   "));
        assert!(!has_usable_path(""));
        assert!(has_usable_path("file:D:/Programs/Seeku/Seeku.exe"));
        assert!(has_usable_path("D:/Programs/Seeku"));
    }

    /// Windows Search サービスが利用可能な環境でだけ実行する実検索テスト。
    /// `SEEKU_TEST_LIVE_SEARCH=1 cargo test --lib` で有効化します。
    #[test]
    fn live_search_against_windows_search() {
        if std::env::var_os("SEEKU_TEST_LIVE_SEARCH").is_none() {
            return;
        }
        let results = query("seeku").expect("Windows Search への検索に失敗しました");
        println!("ネイティブ検索結果: {results:?}");
        assert!(
            results.iter().any(|(_, path)| path.contains("Seeku")),
            "期待する検索結果が見つかりませんでした: {results:?}"
        );

        // 大量ヒットと 0 件ヒットでもエラーにならないことを確認します。
        let many = query("a").expect("大量結果の検索に失敗しました");
        println!("「a」の検索結果件数: {}", many.len());
        let none = query("seeku-no-such-item-zzzz")
            .expect("0 件の検索に失敗しました");
        assert!(none.is_empty(), "0 件のはずの検索に結果が返りました: {none:?}");
    }
}

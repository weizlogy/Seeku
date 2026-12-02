// リリースビルドで Windows に追加のコンソールウィンドウが表示されるのを防ぎます。削除しないでください。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
  app_lib::run();
}

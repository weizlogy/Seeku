// 定数をここにまとめます。
export const baseHeight = 50;
export const itemHeight = 35;
export const messageLineHeight = 25;
export const maxHeight = 400;
export const INITIAL_ITEMS_TO_LOAD = 30;
export const RENDER_BUFFER_ITEMS = 10;
export const FOCUS_RETRY_LIMIT = 30;
export const SCROLL_DEBOUNCE_MS = 50;
export const DEFAULT_WINDOW_WIDTH = 500;
export const DEFAULT_WINDOW_OPACITY = 1.0;
export const DEFAULT_WINDOW_BACKGROUND_COLOR = '#FFFFFF'; // ウィンドウの既定の背景色です。
export const DEFAULT_MAX_HISTORY_COUNT = 20;
export const SETTINGS_KEY_MAX_SEARCH_HISTORY = 'maxSearchHistory';
export const DEFAULT_FONT_SIZE = 16; // 既定のフォントサイズ (px) です。
export const DEFAULT_FONT_FAMILY = "Consolas, 'Courier New', monospace"; // 既定のフォントファミリーです。
export const MIN_FONT_SIZE = 8; // 設定可能なフォントサイズの下限です。
export const MAX_FONT_SIZE = 72; // 設定可能なフォントサイズの上限です。
export const DEFAULT_TOGGLE_SHORTCUT = 'ctrl+alt+space'; // 表示/非表示を切り替える既定のショートカットです。
export const DEFAULT_FONT_COLOR = '#333333'; // 既定の文字色です。

/**
 * フォントサイズの変化に応じて固定寸法をスケールします。
 * CSS 側でも --seeku-font-scale を使って同じ倍率で描画します。
 */
export function scaleWithFontSize(basePx: number, fontSize: number): number {
  // CSS の calc() と同じ値にするため、整数化せずそのまま返します。
  return basePx * (fontSize / DEFAULT_FONT_SIZE);
}
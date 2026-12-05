import { PhysicalPosition } from '@tauri-apps/api/window';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { invoke } from '@tauri-apps/api/core';
import type { WindowSettings } from './types';
import {
  DEFAULT_FONT_FAMILY,
  DEFAULT_WINDOW_OPACITY,
  DEFAULT_WINDOW_BACKGROUND_COLOR,
  DEFAULT_MAX_HISTORY_COUNT,
  SETTINGS_KEY_MAX_SEARCH_HISTORY,
  DEFAULT_FONT_SIZE,
  DEFAULT_FONT_COLOR,
  DEFAULT_TOGGLE_SHORTCUT
} from './constants'; // 既定値をインポートします。

/**
 * 指定されたフォントファミリーを優先して使用し、見つからない場合は
 * 既定のフォントファミリーにフォールバックする CSS 文字列を生成します。
 * @param fontFamily 優先して使用するフォントファミリー (空文字や既定値の場合は既定値のみ)
 */
export function buildFontFamily(fontFamily?: string | null): string {
  // インライン style への注入を防ぐため、CSS の区切り文字を除去します。
  const sanitized = (fontFamily ?? '').replace(/[;{}<>]/g, '').trim();
  if (!sanitized || sanitized === DEFAULT_FONT_FAMILY) {
    return DEFAULT_FONT_FAMILY;
  }
  if (sanitized.endsWith(DEFAULT_FONT_FAMILY)) {
    return sanitized; // 既に既定のフォールバックが含まれている場合は重複させません。
  }
  return `${sanitized}, ${DEFAULT_FONT_FAMILY}`;
}

/**
 * ウィンドウの初期設定を適用します。
 * @param settings ウィンドウ設定
 * @returns Promise<void>
 */
export async function applyInitialSettings(settings: WindowSettings | null, setState: (key: string, value: any) => void): Promise<void> {
  const currentAppWindow = WebviewWindow.getCurrent();
  const promises: Promise<any>[] = [];

  // Svelte 側の状態を更新します。
  // settings が null や undefined の場合も、既定値で初期化します。
  const width = settings?.width; // settings が null の場合も考慮します。
  const x = settings?.x;
  const y = settings?.y;
  const opacity = settings?.opacity ?? DEFAULT_WINDOW_OPACITY; // opacity がない場合は既定値を使用します。
  const displayLimit = settings?.displayLimit ?? -1; // displayLimit がない場合は -1（無制限）を使用します。
  const backgroundColor = settings?.backgroundColor ?? DEFAULT_WINDOW_BACKGROUND_COLOR; // backgroundColor がない場合は既定値を使用します。
  const fontSize = settings?.fontSize ?? DEFAULT_FONT_SIZE; // fontSize がない場合は既定値を使用します。
  // 以前保存された値にもフォールバックを付与して読み込みます。
  const fontFamily = buildFontFamily(settings?.fontFamily);
  const fontColor = settings?.fontColor ?? DEFAULT_FONT_COLOR; // fontColor がない場合は既定値を使用します。
  const shortcut = settings?.shortcut ?? DEFAULT_TOGGLE_SHORTCUT; // shortcut がない場合は既定値を使用します。

  setState('currentOpacity', Math.round(opacity * 100)); // 0～100 に変換して Svelte 側で管理します。
  setState('displayLimit', displayLimit);
  setState('currentBackgroundColor', backgroundColor);
  setState('currentFontSize', fontSize);
  setState('currentFontFamily', fontFamily);
  setState('currentFontColor', fontColor);
  setState('currentShortcut', shortcut);

  if (settings) {
    if (width !== undefined) {
      setState('currentWindowWidth', width);
      // 幅の初期設定は Tauri 側が前回終了時の値を保持している場合が多いため、
      // ここでは状態のみを更新します。
    }
    if (x !== undefined && y !== undefined) {
      setState('currentWindowX', x);
      setState('currentWindowY', y);
      promises.push(currentAppWindow.setPosition(new PhysicalPosition(x, y))); // 位置は API で設定します。
    }
  }

  // 設定に幅がない場合は、現在のウィンドウ幅を取得して Svelte の状態を更新します。
  if (width === undefined) {
    promises.push(currentAppWindow.innerSize().then(size => setState('currentWindowWidth', size.width)));
  }

  setState(
    'maxHistoryCount', // page.svelte 側の変数名に合わせます。
    settings?.[SETTINGS_KEY_MAX_SEARCH_HISTORY] ?? DEFAULT_MAX_HISTORY_COUNT
  );
  await Promise.all(promises);
}

/**
 * Rust からウィンドウ設定を読み込みます。
 */
export async function loadWindowSettings(): Promise<WindowSettings> {
  return await invoke<WindowSettings>('load_window_settings');
}

/**
 * Rust へウィンドウ設定を保存します。
 * settings オブジェクトには、保存する項目のみを含めて渡します。
 */
export async function saveWindowSettings(settings: WindowSettings): Promise<void> {
  await invoke('save_window_settings', { settings });
}

export {};

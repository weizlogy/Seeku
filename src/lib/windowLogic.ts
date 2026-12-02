import { PhysicalPosition } from '@tauri-apps/api/window';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { invoke } from '@tauri-apps/api/core';
import type { WindowSettings } from './types';
import {
  DEFAULT_WINDOW_OPACITY,
  DEFAULT_WINDOW_BACKGROUND_COLOR,
  DEFAULT_MAX_HISTORY_COUNT,
  SETTINGS_KEY_MAX_SEARCH_HISTORY
} from './constants'; // 既定値をインポートします。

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

  setState('currentOpacity', Math.round(opacity * 100)); // 0～100 に変換して Svelte 側で管理します。
  setState('displayLimit', displayLimit);
  setState('currentBackgroundColor', backgroundColor);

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

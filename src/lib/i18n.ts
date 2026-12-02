import { register, init, getLocaleFromNavigator, locale as currentLocaleStore, t } from 'svelte-i18n';
import type { Writable } from 'svelte/store';

// 利用可能なロケールのリストを保持します。
export const availableLocales: string[] = [];

// 型定義を明示します。
// register 関数の第二引数の型は、動的インポートされた JSON モジュールを返す関数です。
// JSON モジュールの型を厳密に定義することもできますが、
// ここでは Record<string, any>（キーが文字列で値が任意の型）を使用します。
function registerLocale(locale: string, loader: () => Promise<Record<string, any>>): void {
  register(locale, loader);
  if (!availableLocales.includes(locale)) {
    availableLocales.push(locale);
  }
}
registerLocale('en', (): Promise<Record<string, any>> => import('./locales/en.json'));
registerLocale('ja', (): Promise<Record<string, any>> => import('./locales/ja.json'));
// 他の言語もここに追加します。例: register('es', (): Promise<Record<string, any>> => import('./locales/es.json'));

// ブラウザの言語設定、localStorage、フォールバックの順で初期ロケールを決定します。
const initialLocale: string | null = (() => {
  if (typeof window !== 'undefined') { // ブラウザ環境でのみ実行します。
    return localStorage.getItem('lang') || getLocaleFromNavigator();
  }
  return null; // SSR 時などは null を返します。
})();

init({
  fallbackLocale: 'en', // 翻訳が見つからない場合の既定言語です。
  initialLocale: initialLocale || 'en', // 初期表示する言語です（null の場合はフォールバック言語を使用します）。
});

// currentLocaleStore の型を Writable<string | null> として明示します。
// svelte-i18n の locale は string | null | undefined を許容する Writable ストアです。
export const currentLocale: Writable<string | null | undefined> = currentLocaleStore;

// Svelte ファイルから使用できるように翻訳関数をエクスポートします。
export const $_ = t;

// 言語設定を保存・更新します。
export function setLocale(newLocale: string): void {
  currentLocale.set(newLocale);
  if (typeof window !== 'undefined') { // ブラウザ環境でのみ実行します。
    localStorage.setItem('lang', newLocale); // localStorage に保存します。
  }
}

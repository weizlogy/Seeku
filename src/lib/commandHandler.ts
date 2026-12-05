/**
 * コマンド処理を担当するモジュールです。
 */
import { $_ } from '$lib/i18n'; // 翻訳関数をインポートします。
import { get } from 'svelte/store'; // get関数をインポートします。
import {
  DEFAULT_FONT_SIZE,
  DEFAULT_FONT_FAMILY,
  DEFAULT_FONT_COLOR,
  DEFAULT_TOGGLE_SHORTCUT,
  MIN_FONT_SIZE,
  MAX_FONT_SIZE
} from '$lib/constants'; // フォント・ショートカットの既定値と範囲です。

// コマンドごとの処理を関数に切り出します。
// これにより、handleCommand関数を簡潔に保ち、
// 各コマンドの処理内容を分かりやすくします。

/**
 * ヘルプコマンドを処理します。
 * @param setMessage 画面にメッセージを表示するための関数
 */
function handleHelpCommand(setMessage: (msg: string) => void): void {
  const t = get($_); // 翻訳関数を取得します。

  // ヘルプに表示するコマンドと説明文のキーを定義します。
  // 表示形式もここで管理します。
  const helpCommands: Array<{ name: string; descriptionKey: string; alias?: string }> = [
    { name: 'help', descriptionKey: 'commands.help.description.help' },
    { name: 'opacity', descriptionKey: 'commands.help.description.opacity' },
    { name: 'bgcolor', descriptionKey: 'commands.help.description.bgcolor', alias: 'backgroundcolor' }, // エイリアスも考慮します。
    { name: 'history', descriptionKey: 'commands.help.description.history' },
    { name: 'lang', descriptionKey: 'commands.help.description.lang' }, // 言語コマンドのヘルプです。
    { name: 'rh', descriptionKey: 'commands.help.description.runhistory', alias: 'runhistory' }, // 実行履歴コマンドのヘルプです。
    { name: 'fontsize', descriptionKey: 'commands.help.description.fontsize' }, // フォントサイズ変更コマンドのヘルプです。
    { name: 'fontfamily', descriptionKey: 'commands.help.description.fontfamily' }, // フォントファミリー変更コマンドのヘルプです。
    { name: 'fontcolor', descriptionKey: 'commands.help.description.fontcolor' }, // 文字色変更コマンドのヘルプです。
    { name: 'shortcut', descriptionKey: 'commands.help.description.shortcut' }, // 表示/非表示ショートカット変更コマンドのヘルプです。
    // コマンドを追加する場合は、ここにも追加します。
  ];

  // ヘルプメッセージの共通部分（基本的な使い方など）を取得します。
  let helpMessage = t('commands.help.intro') + '\n';
  helpMessage += t('commands.help.commandListHeader') + '\n';
  helpMessage += '--------------------------------------\n';

  // 各コマンドの説明をリストに追加します。
  helpCommands.forEach(cmd => {
    helpMessage += `・/${cmd.name}: ${t(cmd.descriptionKey)}\n`;
  });

  setMessage(helpMessage);
}

/**
 * 透明度コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
async function handleOpacityCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setOpacity?: (opacityValue: number) => Promise<void>;
    currentOpacity?: number;
    // 背景色変更用のオプションを追加する場合は、ここに記述します。
    // setBackgroundColor?: (color: string) => void;
  }
): Promise<void> {
  const { setOpacity, currentOpacity } = options || {};
  if (!setOpacity || currentOpacity === undefined) {
    setMessage(get($_)('commands.opacity.notSupported'));
    return;
  }

  const valueArg = commandParts[1];
  if (!valueArg) {
    setMessage(`現在のウィンドウの透明度は ${currentOpacity}% です。`);
  } else {
    const value = parseInt(valueArg, 10); // 数値に変換します。
    if (isNaN(value) || value < 0 || value > 100) {
      setMessage(get($_)('commands.opacity.invalidValueExample', { values: { example: '/opacity 80' } }));
    } else {
      // 透明度を設定します。
      await setOpacity(value);
      setMessage(get($_)('commands.opacity.set', { values: { opacity: value } }));
    }
  }
}

// 背景色コマンド用の処理関数です。
/**
 * 背景色コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
function handleBackgroundColorCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setBackgroundColor?: (color: string) => void;
    currentBackgroundColor?: string;
  }
): void {
  const { setBackgroundColor, currentBackgroundColor } = options || {};
  if (!setBackgroundColor) {
    setMessage(get($_)('commands.bgcolor.notSupported'));
    return;
  }

  const colorArg = commandParts.slice(1).join(' '); // 色名にスペースが含まれる場合にも対応します。

  if (!colorArg) {
    if (currentBackgroundColor) {
      setMessage(get($_)('commands.bgcolor.current', { values: { color: currentBackgroundColor } }));
    } else {
      setMessage(get($_)('commands.bgcolor.specifyColorExample', { values: { example1: '/bgcolor lightblue', example2: '/bgcolor #RRGGBB' } }));

    }
  } else {
    setBackgroundColor(colorArg);
    setMessage(get($_)('commands.bgcolor.set', { values: { color: colorArg } }));
  }
}

// 検索履歴コマンド用の処理関数です。
/**
 * 検索履歴コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
async function handleHistoryCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    searchHistory?: string[];
    setSearchHistory?: (newHistory: string[]) => void;
    saveSearchHistory?: () => Promise<void>;
    // maxHistoryCount はここでは直接使用しません。将来的に設定コマンドを追加する場合は渡します。
  }
): Promise<void> {
  const { searchHistory, setSearchHistory, saveSearchHistory } = options || {};

  if (!searchHistory || !setSearchHistory || !saveSearchHistory) {
    setMessage(get($_)('commands.history.error'));
    return;
  }

  if (commandParts[1]?.toLowerCase() === 'clear') {
    setSearchHistory([]);
    await saveSearchHistory().catch(e => console.error('検索履歴の消去結果の保存に失敗しました。', e));
    setMessage(get($_)('commands.history.cleared'));
  } else if (searchHistory.length === 0) {
    setMessage(get($_)('commands.history.empty'));
  } else {
    const historyText = "検索履歴です。(Ctrl+↑/↓ で入力欄に表示できます。)\n--------------------\n" + searchHistory.join('\n');
    setMessage(historyText);
  }
}

/**
 * 言語設定コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
function handleLangCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setLocale?: (newLocale: string) => void;
    currentLocale?: string | null | undefined; // i18nストアの型に合わせます。
    availableLocales?: string[];
  }
): void {
  const t = get($_); // 翻訳関数を取得します。
  const { setLocale, currentLocale, availableLocales } = options || {};

  if (!setLocale || !availableLocales) {
    setMessage(t('commands.lang.notSupported'));
    return;
  }

  const langArg = commandParts[1]?.toLowerCase();

  if (!langArg) {
    const currentLangDisplay = currentLocale || t('commands.lang.currentUnknown'); // nullやundefinedの場合の表示です。
    const availableLangsText = availableLocales.join(', ');
    const msg1 = t('commands.lang.currentAndAvailable', { values: { current: currentLangDisplay, available: availableLangsText } } as any);
    const msg2 = t('commands.lang.usageExample', { values: { example: '/lang en' } } as any);
    setMessage(
      msg1 + `\n` + msg2
    );
  } else {
    if (availableLocales.includes(langArg)) {
      setLocale(langArg);
      setMessage(t('commands.lang.set', { values: { lang: langArg } } as any));
    } else {
      setMessage(
        t('commands.lang.invalidLang', { values: { lang: langArg } } as any) + `\n` + t('commands.lang.availableList', { values: { available: availableLocales.join(', ') } } as any)
      );
    }
  }
}

/**
 * フォントサイズ変更コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
async function handleFontSizeCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setFontSize?: (size: number) => void | Promise<void>;
    currentFontSize?: number;
  }
): Promise<void> {
  const t = get($_);
  const { setFontSize, currentFontSize } = options || {};
  if (!setFontSize || currentFontSize === undefined) {
    setMessage(t('commands.fontsize.notSupported'));
    return;
  }

  const arg = commandParts[1]?.toLowerCase();
  if (!arg) {
    setMessage(t('commands.fontsize.current', { values: { size: currentFontSize } }));
    return;
  }
  if (arg === 'reset') {
    await setFontSize(DEFAULT_FONT_SIZE);
    setMessage(t('commands.fontsize.reset', { values: { size: DEFAULT_FONT_SIZE } }));
    return;
  }

  const size = parseInt(arg, 10);
  if (isNaN(size) || size < MIN_FONT_SIZE || size > MAX_FONT_SIZE) {
    setMessage(t('commands.fontsize.invalidValueExample', { values: { example: '/fontsize 18' } }));
    return;
  }
  await setFontSize(size);
  setMessage(t('commands.fontsize.set', { values: { size } }));
}

/**
 * フォントファミリー変更コマンドを処理します。
 * スペースを含むフォント名にも対応するため、引数は連結して扱います。
 */
async function handleFontFamilyCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setFontFamily?: (family: string) => void | Promise<void>;
    currentFontFamily?: string;
  }
): Promise<void> {
  const t = get($_);
  const { setFontFamily, currentFontFamily } = options || {};
  if (!setFontFamily || currentFontFamily === undefined) {
    setMessage(t('commands.fontfamily.notSupported'));
    return;
  }

  // 前後の引用符を取り除きます (例: /fontfamily "M PLUS 1 Code")。
  const familyArg = commandParts.slice(1).join(' ').trim().replace(/^(['"])(.*)\1$/, '$2');
  if (!familyArg) {
    setMessage(t('commands.fontfamily.current', { values: { family: currentFontFamily } }));
    return;
  }
  if (familyArg.toLowerCase() === 'reset') {
    await setFontFamily(DEFAULT_FONT_FAMILY);
    setMessage(t('commands.fontfamily.reset', { values: { family: DEFAULT_FONT_FAMILY } }));
    return;
  }

  await setFontFamily(familyArg);
  setMessage(t('commands.fontfamily.set', { values: { family: familyArg } }));
}

/**
 * 文字色変更コマンドを処理します。
 */
async function handleFontColorCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setFontColor?: (color: string) => void | Promise<void>;
    currentFontColor?: string;
  }
): Promise<void> {
  const t = get($_);
  const { setFontColor, currentFontColor } = options || {};
  if (!setFontColor || currentFontColor === undefined) {
    setMessage(t('commands.fontcolor.notSupported'));
    return;
  }

  const colorArg = commandParts.slice(1).join(' ').trim().replace(/^(['"])(.*)\1$/, '$2');
  if (!colorArg) {
    setMessage(t('commands.fontcolor.current', { values: { color: currentFontColor } }));
    return;
  }
  if (colorArg.toLowerCase() === 'reset') {
    await setFontColor(DEFAULT_FONT_COLOR);
    setMessage(t('commands.fontcolor.reset', { values: { color: DEFAULT_FONT_COLOR } }));
    return;
  }

  // CSS として有効な色かどうかを判定します (環境によっては CSS.supports がありません)。
  const isSupportedColor = typeof CSS !== 'undefined' && typeof CSS.supports === 'function'
    ? CSS.supports('color', colorArg)
    : /^(#[\da-f]{3,8}|[a-z]+|rgba?\(.+\))$/i.test(colorArg);
  if (!isSupportedColor) {
    setMessage(t('commands.fontcolor.invalidColorExample', { values: { example: '/fontcolor #00FF00' } }));
    return;
  }

  await setFontColor(colorArg);
  setMessage(t('commands.fontcolor.set', { values: { color: colorArg } }));
}

/**
 * ウィンドウの表示/非表示を切り替えるショートカットの変更コマンドを処理します。
 */
async function handleShortcutCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    setShortcut?: (shortcut: string) => Promise<void>;
    currentShortcut?: string;
  }
): Promise<void> {
  const t = get($_);
  const { setShortcut, currentShortcut } = options || {};
  if (!setShortcut || currentShortcut === undefined) {
    setMessage(t('commands.shortcut.notSupported'));
    return;
  }

  const shortcutArg = commandParts.slice(1).join(' ').trim().replace(/^(['"])(.*)\1$/, '$2');
  if (!shortcutArg) {
    setMessage(t('commands.shortcut.current', { values: { shortcut: currentShortcut } }));
    return;
  }

  const isReset = shortcutArg.toLowerCase() === 'reset';
  const newShortcut = isReset ? DEFAULT_TOGGLE_SHORTCUT : shortcutArg.toLowerCase();
  try {
    await setShortcut(newShortcut);
    setMessage(t(isReset ? 'commands.shortcut.reset' : 'commands.shortcut.set', { values: { shortcut: newShortcut } }));
  } catch (e) {
    const error = e instanceof Error ? e.message : String(e);
    setMessage(t('commands.shortcut.invalid', { values: { shortcut: newShortcut, error } }));
  }
}

// 実行履歴コマンド用の処理関数です。
/**
 * 実行履歴コマンドを処理します。
 * @param commandParts コマンドの引数部分の配列
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要なオプション
 */
async function handleRunHistoryCommand(
  commandParts: string[],
  setMessage: (msg: string) => void,
  options?: {
    runHistory?: string[];
    setRunHistory?: (newHistory: string[]) => void;
    saveRunHistory?: () => Promise<void>;
    maxRunHistoryCount?: number;
    setMaxRunHistoryCount?: (newCount: number) => Promise<void>;
    executePath?: (path: string, runAsAdmin?: boolean) => Promise<void>;
  }
): Promise<void> {
  const t = get($_);
  const {
    runHistory,
    setRunHistory,
    saveRunHistory,
    maxRunHistoryCount,
    setMaxRunHistoryCount,
    executePath
  } = options || {};

  if (!runHistory || !setRunHistory || !saveRunHistory || !setMaxRunHistoryCount || !executePath) {
    setMessage(t('commands.runhistory.error'));
    return;
  }

  const subCommand = commandParts[1]?.toLowerCase();
  const arg = commandParts[2];

  if (subCommand === 'clear') {
    setRunHistory([]);
    await saveRunHistory().catch(e => console.error(t('commands.runhistory.clearError'), e));
    setMessage(t('commands.runhistory.cleared'));
  } else if (subCommand === 'limit') {
    if (!arg) {
      setMessage(t('commands.runhistory.limit.current', { values: { count: maxRunHistoryCount ?? t('commands.runhistory.limit.notSet') } }));
      return;
    }
    const newLimit = parseInt(arg, 10);
    if (isNaN(newLimit) || newLimit < 0) {
      setMessage(t('commands.runhistory.limit.invalidNumber', { values: { example: '/rh limit 20' } }));
      return;
    }
    try {
      await setMaxRunHistoryCount(newLimit);
      setMessage(t('commands.runhistory.limit.set', { values: { count: newLimit } }));
    } catch (e) {
      console.error(t('commands.runhistory.limit.setError'), e);
      setMessage(t('commands.runhistory.limit.setErrorMsg'));
    }
  } else if (subCommand && !isNaN(parseInt(subCommand, 10))) {
    const index = parseInt(subCommand, 10) - 1;
    if (index >= 0 && index < runHistory.length) {
      const path = runHistory[index];
      setMessage(t('commands.runhistory.executing', { values: { path } }));
      await executePath(path).catch((e: any) => setMessage(t('commands.runhistory.execError', { values: { path, error: e.message } })));
    } else {
      setMessage(t('commands.runhistory.invalidIndex', { values: { index: subCommand } }));
    }
  } else if (!subCommand && runHistory.length === 0) {
    setMessage(t('commands.runhistory.empty'));
  } else if (!subCommand) {
    const historyText = t('commands.runhistory.listHeader') + '\n--------------------\n' + runHistory.map((item, index) => `${index + 1}: ${item}`).join('\n');
    setMessage(historyText);
  } else {
    setMessage(t('commands.runhistory.unknownSubCommand', { values: { subCommand } }));
  }
}

// コマンド名と処理関数を対応付けるオブジェクトです。
// ディスパッチテーブルに相当します。
const commandMap: {
  [key: string]: (
    commandParts: string[],
    setMessage: (msg: string) => void,
    options?: {
      setOpacity?: (opacityValue: number) => Promise<void>;
      currentOpacity?: number;
      setBackgroundColor?: (color: string) => void;
      currentBackgroundColor?: string;
      // 履歴関連のオプションです。
      searchHistory?: string[];
      setSearchHistory?: (newHistory: string[]) => void;
      saveSearchHistory?: () => Promise<void>;
      setLocale?: (newLocale: string) => void; // 言語設定用です。
      currentLocale?: string | null | undefined; // 現在の言語の取得用です。
      availableLocales?: string[]; // 利用可能な言語のリスト用です。
      // 実行履歴関連のオプションです。
      runHistory?: string[];
      setRunHistory?: (newHistory: string[]) => void;
      saveRunHistory?: () => Promise<void>;
      maxRunHistoryCount?: number;
      setMaxRunHistoryCount?: (newCount: number) => Promise<void>;
      executePath?: (path: string, runAsAdmin?: boolean) => Promise<void>;
      // フォント・ショートカット関連のオプションです。
      setFontSize?: (size: number) => void | Promise<void>;
      currentFontSize?: number;
      setFontFamily?: (family: string) => void | Promise<void>;
      currentFontFamily?: string;
      setFontColor?: (color: string) => void | Promise<void>;
      currentFontColor?: string;
      setShortcut?: (shortcut: string) => Promise<void>;
      currentShortcut?: string;
    }
  ) => Promise<void> | void; // 非同期処理を含むコマンドがあるため、Promise<void> | void を返します。
} = {
  help: (parts, setMessage) => handleHelpCommand(setMessage),
  opacity: handleOpacityCommand,
  bgcolor: handleBackgroundColorCommand,
  backgroundcolor: handleBackgroundColorCommand, // エイリアスです。
  history: handleHistoryCommand, // 検索履歴コマンドです。
  lang: handleLangCommand, // 言語コマンドです。
  rh: handleRunHistoryCommand, // 実行履歴コマンドです。
  runhistory: handleRunHistoryCommand, // エイリアスです。
  fontsize: handleFontSizeCommand, // フォントサイズ変更コマンドです。
  fontfamily: handleFontFamilyCommand, // フォントファミリー変更コマンドです。
  fontcolor: handleFontColorCommand, // 文字色変更コマンドです。
  shortcut: handleShortcutCommand, // 表示/非表示ショートカット変更コマンドです。
  // コマンドを追加する場合は、ここに登録します。
  // 例: 'anotherCommand': handleAnotherCommand,
};

/**
 * スラッシュから始まるコマンドを処理します。
 * @param command コマンド文字列 (例: "/help")
 * @param setMessage 画面にメッセージを表示するための関数
 * @param options コマンド実行に必要な関数や現在の設定値をまとめたオブジェクトです。
 *   - `setOpacity?`: ウィンドウの透明度を設定する関数 (0-100)
 *   - `currentOpacity?`: 現在の透明度 (0-100)
 *   - `setBackgroundColor?`: 背景色を設定する関数 (CSSで有効な色文字列)
 *   - `currentBackgroundColor?`: 現在の背景色 (CSSで有効な色文字列)
 *   - `searchHistory?`: 現在の検索履歴の配列
 *   - `setSearchHistory?`: 検索履歴を更新する関数
 *   - `saveSearchHistory?`: 検索履歴を永続化する関数
 *   - `setLocale?`: 言語を設定する関数
 *   - `currentLocale?`: 現在の言語 (例: 'en', 'ja')
 *   - `availableLocales?`: 利用可能な言語の配列 (例: ['en', 'ja'])
 *   - `runHistory?`: 現在の実行履歴の配列
 *   - `setRunHistory?`: 実行履歴を更新する関数
 *   - `saveRunHistory?`: 実行履歴を永続化する関数
 *   - `maxRunHistoryCount?`: 現在の実行履歴の最大保存件数
 *   - `setMaxRunHistoryCount?`: 実行履歴の最大保存件数を設定する関数
 *   - `executePath?`: 指定されたパスを実行する関数
 *   - `setFontSize?`: フォントサイズ (px) を設定する関数
 *   - `currentFontSize?`: 現在のフォントサイズ (px)
 *   - `setFontFamily?`: フォントファミリーを設定する関数
 *   - `currentFontFamily?`: 現在のフォントファミリー
 *   - `setFontColor?`: 文字色を設定する関数
 *   - `currentFontColor?`: 現在の文字色
 *   - `setShortcut?`: 表示/非表示ショートカットを設定する関数
 *   - `currentShortcut?`: 現在の表示/非表示ショートカット
 */
export async function handleCommand(
  command: string,
  setMessage: (msg: string) => void,
  // 引数を options オブジェクトにまとめています。
  options?: {
    setOpacity?: (opacityValue: number) => Promise<void>;
    currentOpacity?: number;
    setBackgroundColor?: (color: string) => void;
    currentBackgroundColor?: string;
    // 履歴関連のオプションです。
    searchHistory?: string[];
    setSearchHistory?: (newHistory: string[]) => void;
    saveSearchHistory?: () => Promise<void>;
    setLocale?: (newLocale: string) => void;
    currentLocale?: string | null | undefined;
    availableLocales?: string[];
    // 実行履歴関連のオプションです。
    runHistory?: string[];
    setRunHistory?: (newHistory: string[]) => void;
    saveRunHistory?: () => Promise<void>;
    maxRunHistoryCount?: number;
    setMaxRunHistoryCount?: (newCount: number) => Promise<void>;
    executePath?: (path: string, runAsAdmin?: boolean) => Promise<void>;
    // フォント・ショートカット関連のオプションです。
    setFontSize?: (size: number) => void | Promise<void>;
    currentFontSize?: number;
    setFontFamily?: (family: string) => void | Promise<void>;
    currentFontFamily?: string;
    setFontColor?: (color: string) => void | Promise<void>;
    currentFontColor?: string;
    setShortcut?: (shortcut: string) => Promise<void>;
    currentShortcut?: string;
  }
): Promise<void> {
  const commandParts = command.substring(1).split(' ');
  const actualCommand = commandParts[0].toLowerCase(); // コマンド名を小文字に統一します。

  // commandMap から対応する処理関数を探します。
  const commandFunction = commandMap[actualCommand];

  if (commandFunction) {
    // 見つかった場合は、その関数を実行します。
    // opacity コマンドは非同期処理のため、await で待機します。
    await commandFunction(commandParts, setMessage, options);
  } else {
    // 見つからない場合は、未知のコマンドであることを通知します。
    setMessage(get($_)('commands.unknown', { values: { command: actualCommand } }));
  }
}
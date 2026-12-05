<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { get } from 'svelte/store';
  import { browser } from '$app/environment';
  import { PhysicalSize, PhysicalPosition } from '@tauri-apps/api/window';
  import { invoke } from '@tauri-apps/api/core';
  import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
  import { listen } from '@tauri-apps/api/event';
  import FileIcon from '$lib/icons/fileicon.svelte';
  import FolderIcon from '$lib/icons/foldericon.svelte';
  import type { SearchResult, WindowSettings } from '$lib/types';
  import {
    itemHeight,
    baseHeight,
    messageLineHeight,
    maxHeight,
    scaleWithFontSize,
    INITIAL_ITEMS_TO_LOAD,
    RENDER_BUFFER_ITEMS,
    FOCUS_RETRY_LIMIT,
    DEFAULT_MAX_HISTORY_COUNT,
    DEFAULT_WINDOW_WIDTH,
    DEFAULT_WINDOW_OPACITY,
    DEFAULT_WINDOW_BACKGROUND_COLOR,
    DEFAULT_FONT_SIZE,
    DEFAULT_FONT_FAMILY,
    DEFAULT_FONT_COLOR,
    MIN_FONT_SIZE,
    MAX_FONT_SIZE,
    DEFAULT_TOGGLE_SHORTCUT
  } from '$lib/constants';
  import { fetchItemsFromRust, performSearch, getIconType } from '$lib/searchLogic';
  // SETTINGS_KEY_MAX_SEARCH_HISTORY は windowLogic 側で使用するため、ここでは使用しません。
  import { applyInitialSettings, buildFontFamily, loadWindowSettings, saveWindowSettings as saveWindowSettingsToRust } from '$lib/windowLogic';
  import { setLocale as setI18nLocale, currentLocale as i18nLocaleStore, availableLocales as i18nAvailableLocales, $_ as t } from '$lib/i18n';
  import { createScrollHandler, calcListAndWindowHeight, calcItemCount } from '$lib/listViewLogic';
  import { handleCommand as processCommand } from '$lib/commandHandler'; // コマンド処理の関数です。
  import {
    ensureSelectedItemVisibleAndFocused,
    getItemByGlobalIndex,
    handleRunHistoryModeKeydown,
    handleHelpModeKeydown,
    handleSearchHistoryBrowseKeydown,
    handleNormalSearchKeydown
  } from '$lib/keyboardHandlers';
  import styles from './+page.module.css';

  let searchInput: HTMLInputElement; // 検索入力欄の要素を保持します。
  let searchTerm: string = '';
  let message: string = '';
  // ヘルプの擬似スクロール表示に使用する状態です。
  let isHelpModeActive: boolean = false;    // ヘルプを表示中かどうかのフラグです。
  let helpContentText: string = '';         // 表示するヘルプのテキストです。
  let helpScrollTransformY: number = 0;     // ヘルプのY軸方向の移動量です。
  const HELP_LINE_HEIGHT_PX: number = 18;   // ヘルプ1行あたりの高さです（CSSのline-heightと一致させます）。
  let previousWindowHeightBeforeHelp: number | undefined = undefined; // ヘルプモードに入る前のウィンドウの高さを保持します。
  let initialWindowHeight: number | undefined = undefined; // アプリ起動時のウィンドウの高さを保持します。
  let previousWindowHeightBeforeRunHistory: number | undefined = undefined; // 実行履歴モードに入る前のウィンドウの高さを保持します。
  let messageAreaElementRef: HTMLElement | null = null; // メッセージ表示エリアのDOM要素への参照です。
  let helpInnerContentElementRef: HTMLElement | null = null; // ヘルプのテキスト要素への参照です。

  // 実行履歴に関する状態です。
  let runHistory: string[] = []; // 実行履歴を保持する配列です。新しい項目が先頭になります。
  let isRunHistoryModeActive: boolean = false; // 実行履歴を表示中かどうかのフラグです。
  let selectedRunHistoryIndex: number = -1; // 実行履歴表示中の選択インデックスです（-1は未選択）。

  let visibleItems: SearchResult[] = []; // 現在画面に表示する範囲の項目です。
  let visibleStartIndex: number = 0;     // visibleItems が全体の何番目から始まるかを示す値です。

  let displayLimit: number = -1; // 既定値は無制限です。
  let totalResultsCountFromRust: number = 0; // Rust 側から取得した検索結果の総数です。
  let overflowMessageText = ''; // 表示上限を超えた場合に表示するメッセージです。

  // -1 は入力欄、0 以上は候補リストのインデックスです。
  // selectedIndex は全体のインデックスを指します。
  // visibleItems 内のインデックスではないため注意してください。
  let selectedIndex: number = -1;

  let currentWindowWidth: number | undefined = DEFAULT_WINDOW_WIDTH; // 初期値を設定します。
  let currentWindowX: number | undefined = undefined;
  let currentWindowY: number | undefined = undefined;
  let currentOpacity: number = DEFAULT_WINDOW_OPACITY * 100; // ウィンドウの透明度です。0～100の整数で管理します。
  let currentBackgroundColor: string = DEFAULT_WINDOW_BACKGROUND_COLOR; // ウィンドウの背景色です。CSS で使用できる色文字列です。
  let currentFontSize: number = DEFAULT_FONT_SIZE; // フォントサイズ (px) です。
  let currentFontFamily: string = DEFAULT_FONT_FAMILY; // フォントファミリーです。
  let currentFontColor: string = DEFAULT_FONT_COLOR; // 文字色です。
  let currentShortcut: string = DEFAULT_TOGGLE_SHORTCUT; // 表示/非表示を切り替えるショートカットです。

  // フォントサイズが変わってもレイアウトが崩れないよう、CSS と JS で同じ倍率を使います。
  $: fontScale = currentFontSize / DEFAULT_FONT_SIZE;
  $: effectiveItemHeight = scaleWithFontSize(itemHeight, currentFontSize);
  $: effectiveBaseHeight = scaleWithFontSize(baseHeight, currentFontSize);
  $: effectiveMessageLineHeight = scaleWithFontSize(messageLineHeight, currentFontSize);
  $: effectiveMaxHeight = scaleWithFontSize(maxHeight, currentFontSize);
  $: effectiveHelpLineHeight = scaleWithFontSize(HELP_LINE_HEIGHT_PX, currentFontSize);

  let settingsApplied = false; // 設定が適用されたかどうかのフラグです。
  let initialSettingsError: string | null = null; // 設定の読み込み時に発生したエラーです。
  let listVisibleHeight: number = 0; // リスト表示エリアの実際の高さです（CSS ピクセル）。

  let isLoadingMore = false; // 追加の項目を読み込み中かどうかのフラグです。
  // 検索やクリアの順序性问题で古い結果が復活しないように、世代番号で判定します。
  let searchGeneration = 0;
  let resultsListScrollContainerElement: HTMLElement | null = null; // スクロールコンテナのDOM要素を保持します。
  let justFocusedByKeyEvent = false; // キーイベントでフォーカスした直後かどうかのフラグです。

  // 検索履歴に関する状態です。
  let searchHistory: string[] = []; // 検索履歴を保持する配列です。新しい項目が先頭になります。
  let maxHistoryCount: number = DEFAULT_MAX_HISTORY_COUNT; // 履歴の最大保存件数です。設定から読み込みます。
  let currentHistoryIndex: number = -1; // Ctrl+↑/↓ で履歴を巡回する際のインデックスです（-1は未選択）。
  let userInputBeforeHistoryBrowse: string | null = null; // 履歴を閲覧する前に入力された文字列を一時的に保持します。
  /**
   * 指定された色と透明度から `rgba()` 形式のCSS文字列を生成します。
   * @param color CSSで有効な色文字列 (例: "red", "#FF0000", "rgb(255,0,0)")
   * @param opacityPercent 透明度 (0-100)
   * @returns rgba(r, g, b, a) 形式の文字列
   */
  function getRgbaWithOpacity(color: string, opacityPercent: number): string {
    const alpha = Math.max(0, Math.min(100, opacityPercent)) / 100; // 0.0～1.0 に変換します。

    if (browser) {
      // ブラウザ環境では、DOM を使用して色を解釈します。
      // 一時的なDOM要素を用いてブラウザに色を解釈させ、"rgb(r, g, b)" 形式を取得します。
      const tempEl = document.createElement('div');
      tempEl.style.color = color;
      tempEl.style.display = 'none'; // 画面には表示しません。
      document.body.appendChild(tempEl);
      const computedColor = window.getComputedStyle(tempEl).color;
      document.body.removeChild(tempEl);

      const match = computedColor.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*[\d.]+)?\)/);
      if (match) {
        return `rgba(${match[1]}, ${match[2]}, ${match[3]}, ${alpha})`;
      }
      // DOM での解釈に失敗した場合は、以下のフォールバック処理に進みます。
    }

    // SSR環境、またはブラウザでDOM解釈に失敗した場合のフォールバック処理です。
    // まず、よく使われるHEX形式 (#RRGGBB や #RGB) を直接解析します。
    if (color.startsWith('#')) {
      let hex = color.slice(1);
      let r: number | undefined, g: number | undefined, b: number | undefined;

      if (hex.length === 3) { // #RGB形式です。
        r = parseInt(hex[0] + hex[0], 16);
        g = parseInt(hex[1] + hex[1], 16);
        b = parseInt(hex[2] + hex[2], 16);
      } else if (hex.length === 6) { // #RRGGBB形式です。
        r = parseInt(hex.substring(0, 2), 16);
        g = parseInt(hex.substring(2, 4), 16);
        b = parseInt(hex.substring(4, 6), 16);
      }

      if (r !== undefined && g !== undefined && b !== undefined && !isNaN(r) && !isNaN(g) && !isNaN(b)) {
        return `rgba(${r}, ${g}, ${b}, ${alpha})`;
      }
    }

    // 次に、rgb() または rgba() 形式の場合は、そこからRGB値を取り出します。
    // (元々alphaがあっても、新しい `alpha` で上書きします。)
    const rgbMatch = color.match(/^rgba?\((\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*[\d.]+)?\)$/i);
    if (rgbMatch) {
      return `rgba(${rgbMatch[1]}, ${rgbMatch[2]}, ${rgbMatch[3]}, ${alpha})`;
    }

    // 解釈できなかった場合は、既定の白背景を使用します。
    const contextMessage = browser ? "クライアントサイド" : "サーバーサイド(SSR)";
    console.warn(`${contextMessage}での色の解釈に失敗しました ("${color}")。既定の白背景を使用します。`);
    return `rgba(255, 255, 255, ${alpha})`;
  }

  // リアクティブステートメントで <main> のスタイルを動的に生成します。
  // フォント関連の値もここで反映します (em 単位の余白などがフォントサイズに追従します)。
  $: mainStyle = `background-color: ${getRgbaWithOpacity(currentBackgroundColor, currentOpacity)}; font-size: ${currentFontSize}px; font-family: ${currentFontFamily}; --text-color: ${currentFontColor}; --seeku-font-scale: ${fontScale};`;

  /**
   * ウィンドウの透明度を設定し、設定を保存します。
   * @param opacityValue 0から100の整数
   */
  async function setWindowOpacity(opacityValue: number) {
    currentOpacity = Math.max(0, Math.min(100, opacityValue)); // UI表示用に0～100で保持します。
    await saveSettings();
  }

  /**
   * ウィンドウの背景色を設定し、設定を保存します。
   * @param color CSSで有効な色文字列
   */
  async function setWindowBackgroundColor(color: string) {
    currentBackgroundColor = color;
    await saveSettings();
  }

  /**
   * 現在の設定値をまとめて Rust 側へ保存します。
   * 設定コマンドから呼び出すほか、ウィンドウのリサイズ・移動時にも使用します。
   */
  async function saveSettings() {
    const settings: WindowSettings = {
      width: currentWindowWidth,
      x: currentWindowX,
      y: currentWindowY,
      opacity: currentOpacity / 100,
      displayLimit,
      backgroundColor: currentBackgroundColor,
      maxSearchHistory: maxHistoryCount,
      fontSize: currentFontSize,
      fontFamily: currentFontFamily,
      fontColor: currentFontColor,
      shortcut: currentShortcut
    };
    await saveWindowSettingsToRust(settings);
  }

  /** フォントサイズを設定し、設定を保存します。 */
  async function setFontSize(size: number) {
    currentFontSize = Math.max(MIN_FONT_SIZE, Math.min(MAX_FONT_SIZE, size));
    await saveSettings();
  }

  /** 指定したフォントを優先し、既定のフォントをフォールバックとして設定します。 */
  async function setFontFamily(family: string) {
    currentFontFamily = buildFontFamily(family);
    await saveSettings();
  }

  /** 文字色を設定し、設定を保存します。 */
  async function setFontColor(color: string) {
    // インライン style への注入を防ぎます。色としての妥当性はコマンド側で判定します。
    currentFontColor = color.replace(/[;{}<>]/g, '').trim() || DEFAULT_FONT_COLOR;
    await saveSettings();
  }

  /** 表示/非表示ショートカットを変更し、Rust 側の登録も更新します。 */
  async function setToggleShortcut(shortcut: string) {
    await invoke('set_toggle_shortcut', { shortcut }); // 失敗した場合は状態を変更しません。
    currentShortcut = shortcut.toLowerCase();
    await saveSettings();
  }

  // 検索履歴を Rust 側に保存する関数です。
  async function saveSearchHistoryToBackend() {
    try {
      await invoke('save_search_history_cmd', { history: searchHistory });
    } catch (error) {
      console.error('検索履歴の保存に失敗しました。', error);
      // 頻繁に呼び出されるため、ユーザーへの通知は行わずコンソールログに記録します。
    }
  }

  // 新しい検索語を履歴に追加する関数です。
  function addSearchTermToHistory(term: string) {
    if (!term.trim() || term.startsWith('/')) { // 空の検索語やコマンドは履歴に追加しません。
      return;
    }
    // 新しい検索語を先頭に追加し、重複があれば古い方を削除します。
    const newHistory = [term, ...searchHistory.filter(h => h !== term)];
    searchHistory = newHistory.slice(0, maxHistoryCount); // 最大件数を超えないように切り詰めます。
  }

  // 実行履歴を Rust 側に保存する関数です。
  async function saveRunHistoryToBackend() {
    try {
      // 実行履歴の最大件数は検索履歴と共通の maxHistoryCount を使用します。
      const historyToSave = runHistory.slice(0, maxHistoryCount);
      await invoke('save_run_history_cmd', { history: historyToSave });
    } catch (error) {
      console.error('実行履歴の保存に失敗しました。', error);
    }
  }

  // 実行した項目を実行履歴に追加する関数です。
  function addRunHistoryItem(path: string) {
    if (!path.trim()) { // 空のパスは追加しません。
      return;
    }
    // 新しいパスを先頭に追加し、重複があれば古い方を削除します。
    const newHistory = [path, ...runHistory.filter(h => h !== path)];
    // 実行履歴の最大件数は検索履歴と共通の maxHistoryCount を使用します。
    runHistory = newHistory.slice(0, maxHistoryCount); // 最大件数を超えないように切り詰めます。
    // 履歴に追加した後、非同期で保存します。
    saveRunHistoryToBackend();
  }

  // パス文字列からファイル名（またはディレクトリ名）だけを取り出す関数です。
  function getBaseName(fullPath: string): string {
    if (!fullPath) return '';
    // "file:" スキームがあれば取り除きます。
    const pathWithoutScheme = fullPath.replace(/^file:[/]+/, '');
    // 最後の / または \ の後ろの部分が名前です。
    const lastSlashIndex = Math.max(pathWithoutScheme.lastIndexOf('/'), pathWithoutScheme.lastIndexOf('\\'));
    // / も \ もない場合は、パス全体を名前として扱います。
    return lastSlashIndex === -1 ? pathWithoutScheme : pathWithoutScheme.substring(lastSlashIndex + 1);
  }

 /**
  * 検索キーワードで検索し、結果を表示します。
  */
async function handleSearch() {
  if (isLoadingMore) {
    console.log('前の検索処理が実行中のため、処理を中断しました。');
    return; // 処理を中断します。
  }
  const generation = ++searchGeneration; // ESC でクリアされた場合は古い結果を破棄します。

  // 検索を開始する際に、実行履歴表示モードを解除します。
  if (isRunHistoryModeActive) {
    isRunHistoryModeActive = false;
    selectedRunHistoryIndex = -1; // 選択も解除します。
  }

  // searchTerm が `/` で始まる場合はコマンドとして処理します。
  if (searchTerm.startsWith('/')) {
    let commandOutputMessage = ''; // コマンド処理の結果メッセージを一時的に保持します。
    // ヘルプモードの場合は、一旦解除します。
    if (isHelpModeActive) {
      isHelpModeActive = false;
      helpScrollTransformY = 0;
      // ヘルプモードが終了したため、保持しておいたウィンドウの高さに戻します。
      if (previousWindowHeightBeforeHelp !== undefined && currentWindowWidth !== undefined) {
        try {
          await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeHelp));
        } catch (e) { console.error("ウィンドウの高さの復元に失敗しました。", e); }
        previousWindowHeightBeforeHelp = undefined;
      }
    }

    await processCommand(
      searchTerm,
      (msg) => { commandOutputMessage = msg; }, // コマンドハンドラからのメッセージを受け取ります。
      { // コマンドハンドラに必要な値をまとめて渡します。
        setOpacity: setWindowOpacity,
        currentOpacity: currentOpacity, // 現在の透明度も渡します。
        setBackgroundColor: setWindowBackgroundColor, // 背景色を変更する関数です。
        currentBackgroundColor: currentBackgroundColor, // 現在の背景色です。
        // 履歴管理に必要な情報を渡します。
        searchHistory,
        setSearchHistory: (newHistory: string[]) => { searchHistory = newHistory; },
        saveSearchHistory: saveSearchHistoryToBackend,
        // 実行履歴に関するオプションを渡します。
        runHistory,
        setRunHistory: (newHistory: string[]) => { runHistory = newHistory; },
        saveRunHistory: saveRunHistoryToBackend,
        maxRunHistoryCount: maxHistoryCount, // 実行履歴の最大件数も検索履歴と共通です。
        setMaxRunHistoryCount: async (count: number) => { // 最大件数を設定する関数です。
          maxHistoryCount = count; // Svelte 側の状態を更新します。
          await saveSettings();
        },
        executePath: async (path: string) => { // コマンドからパスを実行する関数です。
          await invoke('open_path', { path }); // Rust 側にパスの実行を依頼します。
          addRunHistoryItem(path); // 実行したパスを履歴に追加します。
        },
        setLocale: setI18nLocale, // 言語設定関数を渡します。
        currentLocale: get(i18nLocaleStore), // 現在のロケールを渡します（get で値を取得）。
        availableLocales: i18nAvailableLocales, // 利用可能なロケールのリストを渡します。
        // フォント・ショートカット変更コマンドに必要な関数と現在値を渡します。
        setFontSize,
        currentFontSize,
        setFontFamily,
        currentFontFamily,
        setFontColor,
        currentFontColor,
        setShortcut: setToggleShortcut,
        currentShortcut,
      }
    );

    if (generation !== searchGeneration) return; // クリア後にコマンドが完了した場合は表示しません。

    if (searchTerm.toLowerCase().startsWith('/help') && commandOutputMessage) {
      // `/help` コマンドの場合は、ヘルプモードを有効にします。
      isHelpModeActive = true;
      helpContentText = commandOutputMessage; // ヘルプのテキストを設定します。
      message = ''; // 通常のメッセージ欄をクリアします。
      visibleItems = []; // 検索結果リストもクリアします。
      totalResultsCountFromRust = 0; // 検索結果がないため0にします。
      selectedIndex = -1; // 選択も解除します。

      // ヘルプモード用にウィンドウの高さを設定します。
      await tick(); // DOM の更新を待ってから要素の高さを取得します。
      const searchInputEl = searchInput;
      if (searchInputEl && currentWindowWidth !== undefined) {
        try {
          const currentSize = await WebviewWindow.getCurrent().innerSize();
          previousWindowHeightBeforeHelp = currentSize.height; // 現在の高さを保持します。

          const searchInputHeight = searchInputEl.offsetHeight || scaleWithFontSize(40, currentFontSize); // 検索入力欄の高さです。
          const helpAreaCssHeight = scaleWithFontSize(300, currentFontSize); // CSS で指定したヘルプエリアの高さです。
          const verticalPaddingAndMargins = scaleWithFontSize(40, currentFontSize); // 上下の余白やマージンなどです。

          const targetWindowHeight = searchInputHeight + helpAreaCssHeight + verticalPaddingAndMargins;

          await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, Math.round(targetWindowHeight)));
          // console.log(`ヘルプモード用にウィンドウサイズを ${currentWindowWidth}x${Math.round(targetWindowHeight)} に変更します。`);
        } catch (e) {
          console.error("ヘルプモード時のウィンドウサイズ変更に失敗しました。", e);
          // 失敗した場合も保持した高さをリセットします（中途半端な状態を防ぐため）。
          previousWindowHeightBeforeHelp = undefined;
        }
      }
    } else if (commandOutputMessage) {
      // 通常のコマンド（ヘルプ以外）のメッセージは message 変数で表示します。
      message = commandOutputMessage;
      visibleItems = []; // 検索結果リストを空にします。
      totalResultsCountFromRust = 0;
      selectedIndex = -1; // 選択も解除します。
    }
    return; // コマンド処理を行った場合は検索しません。
  }
  message = '';
  if (searchTerm.trim() === '') {
    visibleItems = [];
    visibleStartIndex = 0;
    selectedIndex = -1;
    totalResultsCountFromRust = 0;
    return;
  }
  try {
    // 検索を開始する際にヘルプモードを解除します。
    if (isHelpModeActive) {
      isHelpModeActive = false;
      helpScrollTransformY = 0;
      // ヘルプモードが終了したため、保持しておいたウィンドウの高さに戻します。
      if (previousWindowHeightBeforeHelp !== undefined && currentWindowWidth !== undefined) {
        try {
          await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeHelp));
        } catch (e) { console.error("ウィンドウの高さの復元に失敗しました。", e); }
        previousWindowHeightBeforeHelp = undefined;
      }
    }
    isLoadingMore = true;
    const countToLoad = itemsToRenderInView > 0 ? itemsToRenderInView + RENDER_BUFFER_ITEMS * 2 : INITIAL_ITEMS_TO_LOAD;
    const slice = await performSearch(searchTerm, countToLoad);
    if (generation !== searchGeneration) return; // クリア後に古い検索結果が届いた場合は破棄します。
    visibleItems = slice.items;
    visibleStartIndex = 0;
    totalResultsCountFromRust = slice.total_count;
    for (const item of visibleItems) {
      fetchAndSetIconType(item.path);
    }
    // 検索が成功した場合、履歴に追加して保存します。
    if (searchTerm.trim() && !searchTerm.startsWith('/')) {
      addSearchTermToHistory(searchTerm.trim());
      await saveSearchHistoryToBackend(); // 非同期で保存します。
    }
    // selectedIndex = visibleItems.length > 0 ? 0 : -1; 
    // 検索直後は、ユーザーが明示的に選択するまで selectedIndex を -1（入力欄）のままにするため、ここでは設定しません。
    if (totalResultsCountFromRust === 0) {
      message = `「${searchTerm}」は見つからなかったようです。`;
    }
  } catch (error) {
    console.error('検索に失敗しました。', error);
    message = `検索中にエラーが発生しました。\nもう一度お試しください。`;
    visibleItems = [];
    visibleStartIndex = 0;
    selectedIndex = -1;
    totalResultsCountFromRust = 0;
  } finally {
    isLoadingMore = false;
  }
  // 検索結果の数に応じてオーバーフローメッセージを更新します。
  if (displayLimit !== -1 && totalResultsCountFromRust > displayLimit) {
    overflowMessageText = `他に ${totalResultsCountFromRust - displayLimit} 件あります。さらに絞り込んでください。`;
  } else {
    overflowMessageText = '';
  }
  // スクロール位置もリセットします。
  const listContainer = document.querySelector('.results-list-scroll-container');
  if (listContainer) listContainer.scrollTop = 0;

  // 検索が終了したら selectedIndex を -1 に戻し、
  // 入力欄にフォーカスがある状態を明示します。
  // これにより、再度 Enter キーを押した際に項目が意図せず実行されるのを防ぎます。
  selectedIndex = -1;
  currentHistoryIndex = -1; // 履歴の選択もリセットします。
  userInputBeforeHistoryBrowse = null; // 履歴閲覧前の入力もリセットします。
  if (searchInput) { // searchInput が存在する場合
    await tick();    // DOM の更新を待ちます。
    searchInput.focus(); // 入力欄にフォーカスを戻します。
  }
}

/**
 * ESC キーで入力・検索結果・各種モードの状態を一括でクリアします。
 * ウィンドウ自体は閉じず、空の入力欄にフォーカスを戻します。
 */
async function clearAllState() {
  searchGeneration++; // 実行中の検索・コマンドの結果が後から復活しないようにします。

  // 実行履歴モード・ヘルプモードを解除します。
  // 以前の高さに戻すのではなく、最後にベースの高さへ縮めるため、保持値は破棄します。
  if (isRunHistoryModeActive) {
    isRunHistoryModeActive = false;
    selectedRunHistoryIndex = -1;
    previousWindowHeightBeforeRunHistory = undefined;
  }
  if (isHelpModeActive) {
    isHelpModeActive = false;
    helpContentText = '';
    helpScrollTransformY = 0;
    previousWindowHeightBeforeHelp = undefined;
  }

  searchTerm = '';
  message = '';
  visibleItems = [];
  visibleStartIndex = 0;
  totalResultsCountFromRust = 0;
  overflowMessageText = '';
  selectedIndex = -1;
  currentHistoryIndex = -1;
  userInputBeforeHistoryBrowse = null;
  justFocusedByKeyEvent = false;
  itemsToRenderInView = 0;

  // リアクティブな高さ計算を反映させたうえで、確実にベースの高さへ戻します。
  // 幅はユーザーが調整した値を保持します。
  await tick();
  try {
    // PhysicalSize は u32 (整数) のみ受け付けるため、スケール済みの高さを整数化します。
    await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth ?? DEFAULT_WINDOW_WIDTH, Math.round(effectiveBaseHeight)));
  } catch (e) {
    console.error('ウィンドウサイズのクリアに失敗しました。', e);
  }
  searchInput?.focus();
}

/**
 * 指定範囲の項目を取得して表示します。
 */
async function fetchItems(startIndex: number, count: number) {
  if (isLoadingMore) return;
  isLoadingMore = true;
  const generation = searchGeneration; // クリア後に古い結果が届いた場合は破棄します。
  try {
    const slice = await fetchItemsFromRust(startIndex, count);
    if (generation !== searchGeneration) return;
    if (slice.items.length > 0) {
      visibleItems = slice.items;
      visibleStartIndex = Math.max(0, startIndex);
      for (const item of visibleItems) {
        fetchAndSetIconType(item.path);
      }
    }
    totalResultsCountFromRust = slice.total_count;
  } catch (error) {
    console.error('項目の読み込みに失敗しました。', error);
  } finally {
    isLoadingMore = false;
  }
}

/**
 * アイコンタイプを取得して visibleItems に設定します。
 */
async function fetchAndSetIconType(itemPath: string) {
  const itemIndex = visibleItems.findIndex(i => i.path === itemPath);

  if (itemIndex === -1 || visibleItems[itemIndex].iconType !== undefined) {
    // 項目が見つからない、またはアイコンが既に取得・設定済みの場合は何もしません。
    return;
  }

  try {
    const type = await getIconType(itemPath);
    const newVisibleItems = [...visibleItems]; // Svelte のリアクティビティのために新しい配列を作成します。
    const itemToUpdate = newVisibleItems[itemIndex];

    if (type === 'file' || type === 'folder') {
      itemToUpdate.iconType = type;
    } else {
      itemToUpdate.iconType = null; // file でも folder でもない場合は null にします。
    }
    visibleItems = newVisibleItems;
  } catch (error) {
    console.warn(`アイコンタイプの取得に失敗しました (path: ${itemPath}):`, error);
    // エラー時も iconType を null にし、再取得のループを防ぎます。
    try {
      const newVisibleItemsOnError = [...visibleItems];
      if (newVisibleItemsOnError[itemIndex]) { // 念のため、項目が存在するか確認します。
        newVisibleItemsOnError[itemIndex].iconType = null;
        visibleItems = newVisibleItemsOnError;
      }
    } catch (e) {
      // newVisibleItemsOnError[itemIndex] でエラーが発生しても無視します（ほぼ発生しませんが念のため）。
      console.error('アイコンタイプの設定中に予期せぬエラーが発生しました。', e);
    }
  }
}

// ウィンドウ設定の初期化・保存・読み込みは windowLogic.ts の関数を使用します。

  // listVisibleHeight が変化した場合、一度に描画する項目数を再計算します。
  $: if (listVisibleHeight > 0 && effectiveItemHeight > 0) {
    itemsToRenderInView = Math.ceil(listVisibleHeight / effectiveItemHeight);
    // console.log(`リスト表示高さ: ${listVisibleHeight}px, 1項目の高さ: ${effectiveItemHeight}px => 描画項目数: ${itemsToRenderInView}`);
    // 必要に応じて最初の項目群を再取得する場合は、ここに処理を追加します。
  }

  // ensureSelectedItemVisibleAndFocused に渡す共通の引数をまとめます。
  const getBaseFocusArgs = () => ({
    visibleStartIndex,
    visibleItems,
    totalResultsCountFromRust,
    itemsToRenderInView,
    fetchItems,
    setSelectedIndex: (idx: number) => { selectedIndex = idx; },
    tickFn: tick,
    isTriggeredByKeyEvent: true, // キーイベントが原因であることは固定です。
    resetKeyEventFlag: true,    // フォーカスフラグもリセットします。
    RENDER_BUFFER_ITEMS,
    INITIAL_ITEMS_TO_LOAD,
    FOCUS_RETRY_LIMIT,
    itemHeight: effectiveItemHeight,
    setJustFocusedByKeyEvent: (v: boolean) => { justFocusedByKeyEvent = v; },
    resultsContainerElement: resultsListScrollContainerElement // スクロールコンテナの要素を渡します。
  });

  // 新しいインデックスに選択を移し、フォーカスと表示を調整します。
  async function navigateAndFocus(newIndex: number) {
    selectedIndex = newIndex;
    justFocusedByKeyEvent = true; // キー操作でフォーカスしたことを示すフラグを立てます。
    await ensureSelectedItemVisibleAndFocused({
      ...getBaseFocusArgs(),
      selectedIndex: selectedIndex, // 現在の selectedIndex を渡します。
      justFocusedByKeyEvent: justFocusedByKeyEvent, // 現在のフラグの状態を渡します。
    });
    // ensureSelectedItemVisibleAndFocused 内で resetKeyEventFlag が true のため、
    // justFocusedByKeyEvent は false になります。
    await tick(); // DOM の更新を待ちます。
  }

  // 実行履歴の項目を実行してモードを終了する関数です。
  async function executeAndExitRunHistoryMode(itemPath: string) {
    await executeResult({ path: itemPath, name: itemPath, iconType: null }); // 項目を実行します。
    // isRunHistoryModeActive = false;   // 実行履歴モードは維持するため、無効化しています。
    selectedRunHistoryIndex = -1;   // 実行履歴の選択を解除します。

    if (searchInput) {
      await tick(); // DOM の更新や状態変更の反映を待ちます。
      searchInput.focus(); // 検索入力欄にフォーカスを戻します。
    }
  }



  /**
   * キー入力は入力欄や候補項目に限らず、ウィンドウ全体で一括して処理します。
   * こうすることで、マウスクリックでフォーカスが body などに飛んだ後でも
   * 矢印キーによる選択移動が止まりません。
   */
  async function handleKeydown(event: KeyboardEvent) {
    if (event.isComposing) return; // IME の変換中は操作しません。

    // ESC はどのモードでも共通で「状態をクリア」します。
    if (event.key === 'Escape' && !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey) {
      event.preventDefault();
      event.stopPropagation();
      await clearAllState();
      return;
    }

    if (event.target !== searchInput && event.key.length === 1
        && !event.ctrlKey && !event.altKey && !event.metaKey) {
      // 文字が入力された場合は、フォーカスの位置に関係なく入力欄へ戻します。
      currentHistoryIndex = -1;
      userInputBeforeHistoryBrowse = null;
      searchInput?.focus();
    }

    // Shift + ↓/↑ で実行履歴モードを操作します。
    // Shift + ArrowDown/ArrowUp は実行履歴モードの開始とナビゲーションに使用するため、
    // 他のモード別ハンドラより先に処理します。
    if (event.shiftKey && event.key === 'ArrowDown') {
      event.preventDefault(); // 既定のスクロールを防ぎます。
      if (!isRunHistoryModeActive && runHistory.length > 0) {
        // 実行履歴モードに入ります。
        // 実行履歴モードに入る前に、起動時のウィンドウの高さを保持します。
        if (initialWindowHeight !== undefined) {
          previousWindowHeightBeforeRunHistory = initialWindowHeight;
        } else {
          // initialWindowHeight がまだ設定されていない場合（ほぼありませんが念のため）、
          // 現在のウィンドウの高さをフォールバックとして使用します。
          try {
            const currentSize = await WebviewWindow.getCurrent().innerSize();
            previousWindowHeightBeforeRunHistory = currentSize.height;
          } catch (e) { console.error("実行履歴モード開始前のウィンドウ高さの取得に失敗しました（フォールバック）。", e); }
        }
        // 実行履歴表示モードを有効にします。
        selectedRunHistoryIndex = 0; // 最初の項目を選択状態にします。
        // ヘルプモードの場合は解除し、ウィンドウの高さも戻します。
        if (isHelpModeActive) {
          isHelpModeActive = false;
          helpScrollTransformY = 0;
          if (previousWindowHeightBeforeHelp !== undefined && currentWindowWidth !== undefined) {
            try {
              await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeHelp));
            } catch (e) { console.error("ウィンドウの高さの復元に失敗しました。", e); }
            previousWindowHeightBeforeHelp = undefined;
          }
        }
        isRunHistoryModeActive = true; // 他の表示をクリアした後に状態を変更します。
        // 実行履歴モードに入るときは、他の表示をクリアします。
        message = '';
        visibleItems = [];
        totalResultsCountFromRust = 0;
        selectedIndex = -1; // 通常の検索結果の選択も解除します。
      } else if (isRunHistoryModeActive && runHistory.length > 0) {
        // 実行履歴表示モード中は、選択を下に移動します（Shift + ↓ でも移動できます）。
        selectedRunHistoryIndex = Math.min(runHistory.length - 1, selectedRunHistoryIndex + 1);
      }
      return; // Shift + ↓ の処理はここまでです。
    } else if (event.shiftKey && event.key === 'ArrowUp') {
      event.preventDefault(); // 既定のスクロールを防ぎます。
      if (isRunHistoryModeActive && selectedRunHistoryIndex > 0) {
        // 実行履歴表示モード中は、選択を上に移動します（Shift + ↑ でも移動できます）。
        selectedRunHistoryIndex = Math.max(0, selectedRunHistoryIndex - 1);
      } else if (isRunHistoryModeActive && selectedRunHistoryIndex === 0) {
        // 実行履歴表示モード中に最初の項目を選択している状態で Shift+↑ が押された場合はモードを解除します。
        isRunHistoryModeActive = false;
        selectedRunHistoryIndex = -1; // 実行履歴の選択を解除します。
        // モード解除時にウィンドウの高さを元に戻します。
        if (previousWindowHeightBeforeRunHistory !== undefined && currentWindowWidth !== undefined) {
          try {
            await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeRunHistory));
          } catch (e) { console.error("ウィンドウの高さの復元に失敗しました。", e); }
          previousWindowHeightBeforeHelp = undefined;
        }
        await tick(); // DOM の更新やリアクティブな処理を待ちます。

        // モード解除時は検索入力欄にフォーカスを戻します。
        searchInput?.focus();
      }
      return; // Shift + ↑ の処理はここまでです。
    }



    // 実行履歴モードが有効な場合は、そのキー操作を優先します。
    if (isRunHistoryModeActive) {
      await handleRunHistoryModeKeydown(event, {
        runHistory,
        selectedRunHistoryIndex,
        setSelectedRunHistoryIndex: (idx) => selectedRunHistoryIndex = idx,
        executeAndExitRunHistoryMode,
        setIsRunHistoryModeActive: (val) => {
          isRunHistoryModeActive = val;
          if (!val && previousWindowHeightBeforeRunHistory !== undefined && currentWindowWidth !== undefined) {
            WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeRunHistory))
              .catch(e => console.error("ウィンドウの高さの復元に失敗しました。", e))
              .finally(() => previousWindowHeightBeforeRunHistory = undefined);
          }
        },
        focusSearchInput: () => searchInput?.focus(),
      });
      return; // 実行履歴モードでのキー操作が完了した場合は、他の処理を行いません。
    }

    // ヘルプモード中のキー操作を処理します。
    if (isHelpModeActive) {
      await handleHelpModeKeydown(event, {
        helpScrollTransformY,
        setHelpScrollTransformY: (y) => helpScrollTransformY = y,
        HELP_LINE_HEIGHT_PX: effectiveHelpLineHeight,
        messageAreaElementRef,
        helpInnerContentElementRef,
        setIsHelpModeActive: (val) => isHelpModeActive = val,
        setHelpContentText: (text) => helpContentText = text,
        focusSearchInput: () => searchInput?.focus(),
        restoreWindowHeightBeforeHelp: async () => {
          if (previousWindowHeightBeforeHelp !== undefined && currentWindowWidth !== undefined) {
            try {
              await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, previousWindowHeightBeforeHelp));
            } catch (e) { console.error("ウィンドウの高さの復元に失敗しました。", e); }
            previousWindowHeightBeforeHelp = undefined;
          }
        },
        setSelectedIndex: (idx) => selectedIndex = idx,
      });
      // handleHelpModeKeydown 内で return されなかった場合は、
      // 後続の通常検索キー処理に進むことがあるため、ここでは return しません。
      // ヘルプモード専用のキー操作（矢印、Esc）はハンドラ内で stopPropagation されます。
      if (event.defaultPrevented || !isHelpModeActive) { // イベントが処理された、またはモードが解除された場合
         // defaultPrevented は stopPropagation とは異なります。
         // ここでは、モードが解除された場合に後続の処理へ進みます。
      } else {
        return; // ヘルプモードが継続している場合はここで終了します。
      }
    }

    // Ctrl+↑/↓ で検索履歴を操作します。
    if (event.ctrlKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
      event.preventDefault(); // 既定の動作（ページのスクロールなど）を止めます。
      await handleSearchHistoryBrowseKeydown(event, {
        searchHistory,
        currentHistoryIndex,
        setCurrentHistoryIndex: (idx) => currentHistoryIndex = idx,
        userInputBeforeHistoryBrowse,
        setUserInputBeforeHistoryBrowse: (term) => userInputBeforeHistoryBrowse = term,
        setSearchTerm: (term) => searchTerm = term,
        focusAndSelectSearchInput: () => {
          if (searchInput) {
            searchInput.focus();
            searchInput.select();
          }
        }
      });
      return; // 履歴を操作した場合は、他のキー処理を行いません。
    }

    // Ctrl キーが押されておらず、文字入力があった場合は履歴選択モードを解除します。
    // (ただし、矢印キーや Enter、Tab などのナビゲーション系キーは除外します)
    if (!event.ctrlKey && !event.altKey && !event.metaKey && currentHistoryIndex !== -1) {
      if (event.key.length === 1 || event.key === 'Backspace' || event.key === 'Delete') {
        // ユーザーが新しい入力を開始したとみなします。
        currentHistoryIndex = -1;
        // userInputBeforeHistoryBrowse は、履歴選択を終了して自由入力を再開した時点で不要になります。
        // ここでは入力の再開による履歴モードの解除のみを行います。
      }
    }

    // 上記のどのモードにも当てはまらない場合は、通常の検索関連のキー操作を行います。
    await handleNormalSearchKeydown({
      event,
      itemCount,
      selectedIndex,
      navigateAndFocus,
      totalResultsCountFromRust,
      visibleItems,
      visibleStartIndex,
      getItemByGlobalIndexFn: (idx) => getItemByGlobalIndex(idx, visibleStartIndex, visibleItems),
      handleSearch,
      executeResult,
    });
  }

  // ファイルやフォルダを実行する処理です（Windows 用: start コマンドで開きます）。
  async function executeResult(result: SearchResult) {
    if (!result) return;
    // ファイルパスを取得します。
    const path = result.path;
    try {
      // Tauri 経由で OS のコマンドを実行します（invoke で Rust 側に渡します）。
      await invoke('open_path', { path });
        console.log('ファイル/フォルダを開きました。', path);
        // 実行したパスを実行履歴に追加します。
        addRunHistoryItem(path);
    } catch (err) {
        console.error('ファイル/フォルダの実行に失敗しました。', err);
    }
  }

  // ページが表示されたら、キー入力の準備を行います。
  onMount(() => {
    let unlistenResizedFn: (() => void) | undefined;
    let unlistenMovedFn: (() => void) | undefined;
    let unlistenToggleWindowFn: (() => void) | undefined;

    // windowLogic の関数で状態を更新するためのコールバックです。
    const setState = (key: string, value: any) => {
      if (key === 'currentWindowWidth') currentWindowWidth = value;
      if (key === 'currentWindowX') currentWindowX = value;
      if (key === 'currentWindowY') currentWindowY = value;
      if (key === 'currentOpacity') currentOpacity = value; // 0～100 で受け取ります。
      if (key === 'currentBackgroundColor') currentBackgroundColor = value; // 背景色も受け取ります。
      if (key === 'maxHistoryCount') maxHistoryCount = value; // 履歴の最大件数も受け取ります。
      if (key === 'displayLimit') displayLimit = value;
      if (key === 'currentFontSize') currentFontSize = value; // フォントサイズ (px) です。
      if (key === 'currentFontFamily') currentFontFamily = value; // フォントファミリーです。
      if (key === 'currentFontColor') currentFontColor = value; // 文字色です。
      if (key === 'currentShortcut') currentShortcut = value; // 表示/非表示ショートカットです。
    };

    // 設定を読み込んで反映します。
    loadWindowSettings()
      .then(async settings => {
        console.log('設定を読み込みました。', settings);
        await applyInitialSettings(settings, setState);
        initialSettingsError = null;
      })
      .catch(async err => {
        console.error('設定の読み込みに失敗しました。', err);
        initialSettingsError = String(err);
        // エラー時も既定値で初期化します。
        await applyInitialSettings({ width: DEFAULT_WINDOW_WIDTH, opacity: DEFAULT_WINDOW_OPACITY, displayLimit, backgroundColor: DEFAULT_WINDOW_BACKGROUND_COLOR, maxSearchHistory: DEFAULT_MAX_HISTORY_COUNT, fontSize: DEFAULT_FONT_SIZE, fontFamily: DEFAULT_FONT_FAMILY, fontColor: DEFAULT_FONT_COLOR, shortcut: DEFAULT_TOGGLE_SHORTCUT }, setState);
      })
      .finally(async () => {
        settingsApplied = true;
        // 保存済みのショートカットを Rust 側のグローバルホットキーに登録します。
        try {
          await invoke('set_toggle_shortcut', { shortcut: currentShortcut });
        } catch (e) {
          // 他のプロセスが同じキーを使用している場合などでも起動は継続します。
          // /shortcut コマンドで別の組み合わせに変更できます。
          console.error('ショートカットの登録に失敗しました。/shortcut で別のキーに変更できます。', e);
        }
        const currentAppWindow = WebviewWindow.getCurrent();
        await currentAppWindow.show().then(() => {
          // ウィンドウが表示されたら、最初の高さを保持します。
          currentAppWindow.innerSize().then(size => {
            if (initialWindowHeight === undefined) { // まだ設定されていない場合
              initialWindowHeight = size.height;
            }
          }).catch(e => console.error("初期ウィンドウの高さの取得に失敗しました。", e));
          currentAppWindow.isVisible().then(visible => {});
          currentAppWindow.setFocus();
        }).catch(() => {});
      });
    
    // 検索履歴と実行履歴を読み込みます。
    invoke<string[]>('load_search_history_cmd')
      .then(history => {
        searchHistory = history;
        console.log(`検索履歴を ${history.length} 件読み込みました。`);
      })
      .catch(err => console.error('検索履歴の読み込みに失敗しました。', err));

    invoke<string[]>('load_run_history_cmd')
      .then(history => {
        runHistory = history;
        console.log(`実行履歴を ${history.length} 件読み込みました。`);
      })
      .catch(err => console.error('実行履歴の読み込みに失敗しました。', err));

    const currentAppWindow = WebviewWindow.getCurrent();
    currentAppWindow.outerPosition().then(pos => {
      // console.log('Initial window outer position:', pos);
    });
    currentAppWindow.innerSize().then(size => {
      // console.log('Initial window inner size:', size);
      // onMount の初期処理でも高さを保持します。
      if (initialWindowHeight === undefined) { // まだ設定されていない場合
        initialWindowHeight = size.height;
      }
    });
    // キー操作はウィンドウ全体で受け取ります。入力欄や候補項目にフォーカスがなくても
    // 矢印キーなどが機能するように、ここで handleKeydown に集約します。
    window.addEventListener('keydown', handleKeydown);

    const handleMouseDown = (event: MouseEvent) => {
      if (event.ctrlKey) {
        WebviewWindow.getCurrent().startDragging();
      }
    };
    window.addEventListener('mousedown', handleMouseDown);

    // Ctrl + ホイールで透明度を変更します。
    const handleWheel = async (event: WheelEvent) => {
      if (event.ctrlKey) {
        event.preventDefault();
        const deltaY = event.deltaY > 0 ? -5 : 5; // 5% ずつ変更します。
        let newOpacityValue = Math.max(0, Math.min(100, currentOpacity + deltaY));
        newOpacityValue = Math.round(newOpacityValue / 5) * 5; // 5 の倍数に丸めます (0, 5, 10 ... 100)
        if (newOpacityValue === 0) newOpacityValue = 1; // 完全に透明にならないよう最低 1% とします。
        await setWindowOpacity(newOpacityValue); // 0～100 の値を渡します。
      }
    };
    window.addEventListener('wheel', handleWheel, { passive: false });

    currentAppWindow.onResized(async ({ payload: size }) => {
      currentWindowWidth = size.width;
      // 透明度は currentOpacity (0～100) を 100 で割り、0.0～1.0 にして保存します。
      await saveSettings();
    }).then(unlistener => {
      unlistenResizedFn = unlistener;
    });

    currentAppWindow.onMoved(async ({ payload: position }) => {
      currentWindowX = position.x;
      currentWindowY = position.y;
      await saveSettings();
    }).then(unlistener => {
      unlistenMovedFn = unlistener;
    });

    // ホットキーイベントのリスナーを登録します。
    // Rust 側から 'toggle-window' イベントを受信したら、ウィンドウの表示/非表示を切り替えます。
    listen<null>('toggle-window', async () => {
      console.log('ホットキーイベント "toggle-window" を受信しました。');
      const currentAppWindow = WebviewWindow.getCurrent();
      const isVisible = await currentAppWindow.isVisible();
      const isFocused = await currentAppWindow.isFocused();

      if (isVisible && isFocused) {
        // 表示されており、かつフォーカスもされている場合は非表示にします。
        await currentAppWindow.hide();
      } else if (isVisible && !isFocused) {
        // 表示はされているものの、フォーカスが外れている場合はフォーカスを当てます。
        await currentAppWindow.setFocus();
        if (searchInput) {
          currentHistoryIndex = -1; // フォーカス時に履歴選択を解除します。
          userInputBeforeHistoryBrowse = null;
          searchInput.focus(); // 検索欄にもフォーカスを当てます。
        }
      } else {
        // 非表示の場合は、表示してフォーカスを当てます。
        await currentAppWindow.show();
        await currentAppWindow.setFocus(); // 表示したらフォーカスも当てます。
        currentHistoryIndex = -1; // フォーカス時に履歴選択を解除します。
        userInputBeforeHistoryBrowse = null;
        if (searchInput) {
          searchInput.focus(); // 検索欄にもフォーカスを当てます。
        }
      }
    }).then(unlistener => {
      unlistenToggleWindowFn = unlistener; // 解除関数を保存します。
    });

    return () => { // コンポーネントが破棄される際にイベントリスナーを解除します。
      window.removeEventListener('keydown', handleKeydown);
      window.removeEventListener('mousedown', handleMouseDown);
      window.removeEventListener('wheel', handleWheel);
      if (unlistenResizedFn) unlistenResizedFn();
      if (unlistenMovedFn) unlistenMovedFn();
      if (unlistenToggleWindowFn) unlistenToggleWindowFn(); // 忘れずに解除します。
    };
  });

  // 高さ調整のリアクティブブロックです。
  $: if (!isHelpModeActive) { // ヘルプモード以外の場合に、ウィンドウとリストの高さを調整します。
    calcListAndWindowHeight({
      message,
      itemCount,
      overflowMessageText,
      settingsApplied,
      currentWindowWidth,
      baseHeight: effectiveBaseHeight,
      itemHeight: effectiveItemHeight,
      messageLineHeight: effectiveMessageLineHeight,
      maxHeight: effectiveMaxHeight,
      PhysicalSize,
      WebviewWindow,
      setListVisibleHeight: (h) => { listVisibleHeight = h; }
    });
  }

  // メッセージエリア（ヘルプや実行履歴表示用）の高さに合わせてウィンドウの高さを調整する関数です。
  async function adjustWindowHeightForMessageArea(messageAreaEl: HTMLElement | null) {
    if (!messageAreaEl || currentWindowWidth === undefined) return;

    await tick(); // DOM の更新を待ちます。

    const searchInputEl = searchInput;
    if (!searchInputEl) return;

    try {
      const searchInputHeight = searchInputEl.offsetHeight || scaleWithFontSize(40, currentFontSize); // 検索入力欄の高さです。
      const messageAreaActualHeight = messageAreaEl.offsetHeight; // メッセージエリアの実際の高さです。
      const verticalPaddingAndMargins = scaleWithFontSize(40, currentFontSize); // 上下の余白やマージンなどです。

      const targetWindowHeight = searchInputHeight + messageAreaActualHeight + verticalPaddingAndMargins;

      await WebviewWindow.getCurrent().setSize(new PhysicalSize(currentWindowWidth, Math.round(targetWindowHeight)));
    } catch (e) {
      console.error("メッセージエリア表示時のウィンドウサイズ変更に失敗しました。", e);
    }
  }

  // 実行履歴表示モード時のウィンドウの高さを調整するリアクティブ処理です。
  $: if (isRunHistoryModeActive) { adjustWindowHeightForMessageArea(messageAreaElementRef); }

// itemCount は Svelte のリアクティブ変数として宣言します。
$: itemCount = calcItemCount(totalResultsCountFromRust, displayLimit);

// リアクティブな処理を記述します。
// selectedIndex が -1（入力欄にフォーカスがある状態）で、
// かつ justFocusedByKeyEvent が true（キー操作でフォーカスが移動した状態）の場合、
// searchInput（検索入力欄）にフォーカスを当てます。
  $: if (browser && selectedIndex === -1 && justFocusedByKeyEvent && searchInput) {
    tick().then(() => { // DOM の更新を待ってからフォーカスを当てます。
      searchInput.focus();
      // フォーカスを当てたら、justFocusedByKeyEvent フラグを false に戻します。
      // これにより、意図しないタイミングで繰り返しフォーカスが当たるのを防ぎます。
      justFocusedByKeyEvent = false;
    });
  }

$: if (visibleItems.length === 0 && totalResultsCountFromRust === 0) selectedIndex = -1;

let itemsToRenderInView = 0; // 一度に画面へ描画する項目数です（listVisibleHeight から計算します）。
// 検索ボックスにフォーカスが当たった場合は、履歴選択モードを解除します。
function handleSearchInputFocus() {
  selectedIndex = -1;
  currentHistoryIndex = -1;
  userInputBeforeHistoryBrowse = null;
}
// スクロールハンドラを listViewLogic から生成します。
const handleScroll = createScrollHandler({
  isLoadingMoreRef: () => isLoadingMore,
  totalResultsCountFromRustRef: () => totalResultsCountFromRust,
  itemHeightRef: () => effectiveItemHeight,
  itemsToRenderInViewRef: () => itemsToRenderInView,
  visibleStartIndexRef: () => visibleStartIndex,
  visibleItemsRef: () => visibleItems,
  fetchItems
});
</script>

<link href="https://fonts.googleapis.com/css2?family=M+PLUS+1+Code&display=swap" rel="stylesheet">

<main
  class:main-loading={isLoadingMore}
  style={mainStyle}
>
  <div class={styles['search-container']}>
    <input
      type="text"
      bind:value={searchTerm}
      bind:this={searchInput}
      on:focus={handleSearchInputFocus}
      aria-label="検索キーワード"
      class="{styles.input} {isLoadingMore ? styles['input-loading'] : ''}"
    />
  </div>

  {#if isLoadingMore}
    <p class={styles['loading-message']}>検索しています。しばらくお待ちください。</p>
  {/if}

  {#if (isHelpModeActive && helpContentText) || (isRunHistoryModeActive && runHistory.length > 0)}
    <!-- ヘルプモードまたは実行履歴表示モードの場合は、このエリアを使用します。 -->
    <div
      bind:this={messageAreaElementRef}
      class="{styles.message} {styles['message-as-help-scroll']}"
      role="document" 
      aria-live="polite"
    >
      <div
        bind:this={helpInnerContentElementRef}
        class={styles['help-scroll-inner-text']}
        style="transform: translateY({isHelpModeActive ? helpScrollTransformY : 0}px);"
      >
        {#if isHelpModeActive}
          {helpContentText}
        {:else if isRunHistoryModeActive}
          <!-- 実行履歴のリストを表示します。 -->
          <p class={styles['run-history-header']}>{get(t)('commands.runhistory.listHeader')}</p>
          <div class={styles['run-history-list']}>
            <!-- #each でリストの項目を表示します。 -->
            {#each runHistory as itemPath, index (itemPath)}
              {@const isSelected = selectedRunHistoryIndex === index}
              {@const baseName = getBaseName(itemPath)}
              {@const displayPath = itemPath.replace(/^file:[/]+/, '')}
              <!-- キーボード操作はウィンドウ全体の handleKeydown で処理するため、要素側には keydown を設けません。 -->
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <div
                class="{styles.item} {isSelected ? styles.selected : ''}"
                aria-label={itemPath}
                on:click={async () => {
                  selectedRunHistoryIndex = index; // クリックされた項目を選択状態にします。
                  await executeAndExitRunHistoryMode(itemPath);
                }}
                role="option"
                aria-selected={isSelected ? 'true' : 'false'}
                tabindex={isSelected ? 0 : -1}
              >
                {#await getIconType(itemPath) then iconType}
                  <div class={styles['item-icon-area']}>
                    {#if iconType === 'file'}
                      <FileIcon />
                    {:else if iconType === 'folder'}
                      <FolderIcon />
                    {/if}
                  </div>
                {:catch error}
                  <div class={styles['item-icon-area']}></div> <!-- エラー時もレイアウトが崩れないように空の div を配置します。 -->
                {/await}
                <div class={styles['item-text-area']}>
                  <span class={styles['item-name']}>{baseName}</span>
                  {#if displayPath !== baseName}
                    <span class={styles['item-path']} title={displayPath}>{displayPath}</span>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {:else if message && !isHelpModeActive && !isRunHistoryModeActive}
    <p class:error-message={message.includes('エラー')} class={styles.message} role="status" aria-live="polite">{message}</p>
  {/if}

  {#if totalResultsCountFromRust > 0 && !isHelpModeActive && !isRunHistoryModeActive} <!-- ヘルプモードと実行履歴モードでは結果リストを表示しません。 -->
    <div 
      class={styles['results-list-scroll-container']}
      bind:this={resultsListScrollContainerElement}
      style="height: {listVisibleHeight}px; overflow-y: auto;"
      on:scroll={handleScroll}
    >
      <div class={styles['results-list-content']} style="height: {totalResultsCountFromRust * effectiveItemHeight}px; position: relative;">
        {#each visibleItems as item, localIndex (visibleStartIndex + localIndex) }
          {@const globalIndex = visibleStartIndex + localIndex}
          <!-- キーボード操作はウィンドウ全体の handleKeydown で処理するため、要素側には keydown を設けません。 -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            aria-label={item.name}
            title={item.path}
            class="{styles.item} {selectedIndex === globalIndex ? styles.selected : ''}"
            role="option"
            aria-selected={selectedIndex === globalIndex ? 'true' : 'false'}
            on:click={() => { selectedIndex = globalIndex; executeResult(item); }}
            data-index={globalIndex}
            tabindex={selectedIndex === globalIndex ? 0 : -1}
            style="position: absolute; top: {globalIndex * effectiveItemHeight}px; width: 100%;"
          >
            <div class={styles['item-icon-area']}>
              {#if item.iconType === 'file'}
                <FileIcon />
              {:else if item.iconType === 'folder'}
                <FolderIcon />
              {/if}
            </div>
            <div class={styles['item-text-area']}>
              <span class={styles['item-name']}>{item.name}</span>
              {#if item.path !== item.name}
                <span class={styles['item-path']} title={item.path}>{item.path.replace(/^file:/, '')}</span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>
    {#if selectedIndex >= 0 && totalResultsCountFromRust > 0 && visibleItems.length > 0 && !isHelpModeActive && !isRunHistoryModeActive}
      <p class={styles['position-info']}>
        ({selectedIndex + 1} / {totalResultsCountFromRust})
      </p>
    {/if}
    {#if overflowMessageText && totalResultsCountFromRust > displayLimit && !isHelpModeActive && !isRunHistoryModeActive}
      <p class={styles['overflow-message']}>{overflowMessageText}</p>
    {/if}
  {/if}
</main>

<style src="./+page.module.css"></style>

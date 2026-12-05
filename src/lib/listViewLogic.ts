/**
 * リスト表示とスクロール制御に関するロジックをまとめたモジュールです。
 * スクロール時のデータ取得や、リスト・ウィンドウの高さ計算を担当します。
 *
 * 使い方：
 * - createScrollHandler: スクロールイベント時に呼び出すハンドラーを生成します。
 * - calcListAndWindowHeight: 高さを計算します。
 * - calcItemCount: itemCount を計算します。
 */
import { INITIAL_ITEMS_TO_LOAD, RENDER_BUFFER_ITEMS, SCROLL_DEBOUNCE_MS } from './constants';

/**
 * スクロールイベントのデバウンス付きハンドラーを返します。
 */
export function createScrollHandler({
  isLoadingMoreRef,
  totalResultsCountFromRustRef,
  itemHeightRef,
  itemsToRenderInViewRef,
  visibleStartIndexRef,
  visibleItemsRef,
  fetchItems,
}: {
  isLoadingMoreRef: () => boolean;
  totalResultsCountFromRustRef: () => number;
  itemHeightRef: () => number;
  itemsToRenderInViewRef: () => number;
  visibleStartIndexRef: () => number;
  visibleItemsRef: () => any[];
  fetchItems: (start: number, count: number) => void;
}) {
  let scrollTimeout: number;
  return function handleScroll(event: Event) {
    if (isLoadingMoreRef()) return;
    const target = event.target as HTMLElement;
    const scrollTop = target.scrollTop;
    const clientHeight = target.clientHeight;
    clearTimeout(scrollTimeout);
    scrollTimeout = window.setTimeout(() => {
      const totalResultsCountFromRust = totalResultsCountFromRustRef();
      if (totalResultsCountFromRust === 0) return;
      const itemHeight = itemHeightRef();
      const itemsToRenderInView = itemsToRenderInViewRef();
      const visibleStartIndex = visibleStartIndexRef();
      const visibleItems = visibleItemsRef();
      const middleVisibleGlobalIndex = Math.floor((scrollTop + clientHeight / 2) / itemHeight);
      const windowItemCount = (itemsToRenderInView > 0 ? itemsToRenderInView : INITIAL_ITEMS_TO_LOAD) + RENDER_BUFFER_ITEMS * 2;
      let newFetchStartIndex = Math.max(0, middleVisibleGlobalIndex - Math.floor(windowItemCount / 2));
      newFetchStartIndex = Math.min(newFetchStartIndex, Math.max(0, totalResultsCountFromRust - windowItemCount));
      newFetchStartIndex = Math.max(0, newFetchStartIndex);
      if (newFetchStartIndex === visibleStartIndex && visibleItems.length > 0) return;
      const changeThreshold = Math.max(1, Math.floor((itemsToRenderInView > 0 ? itemsToRenderInView : INITIAL_ITEMS_TO_LOAD) / 4));
      if (Math.abs(newFetchStartIndex - visibleStartIndex) < changeThreshold && visibleItems.length > 0) return;
      fetchItems(newFetchStartIndex, windowItemCount);
    }, SCROLL_DEBOUNCE_MS);
  };
}

/**
 * リストとウィンドウの高さを計算します。
 * Svelte のリアクティブブロックから呼び出します。
 */
export function calcListAndWindowHeight({
  message,
  itemCount,
  overflowMessageText,
  settingsApplied,
  currentWindowWidth,
  baseHeight,
  itemHeight,
  messageLineHeight,
  maxHeight,
  PhysicalSize,
  WebviewWindow,
  setListVisibleHeight,
}: {
  message: string;
  itemCount: number;
  overflowMessageText: string;
  settingsApplied: boolean;
  currentWindowWidth: number | undefined;
  // フォントサイズに応じてスケールされた寸法です。
  baseHeight: number;
  itemHeight: number;
  messageLineHeight: number;
  maxHeight: number;
  PhysicalSize: any;
  WebviewWindow: any;
  setListVisibleHeight: (h: number) => void;
}) {
  let currentTotalHeight = baseHeight;
  let actualMessageHeight = 0;
  if (message) {
    const messageLines = message.split('\n').length; // メッセージの行数を数えます。
    actualMessageHeight += messageLineHeight * messageLines; // 行数分の高さを確保します。
  }
  let itemsSectionTargetHeight = 0;
  if (itemCount > 0) {
    itemsSectionTargetHeight = itemCount * itemHeight;
    if (overflowMessageText) actualMessageHeight += messageLineHeight;
  }
  currentTotalHeight += actualMessageHeight + itemsSectionTargetHeight;
  const finalWindowHeight = Math.min(Math.max(currentTotalHeight, baseHeight), maxHeight);
  if (itemCount > 0) {
    let nonListHeight = baseHeight;
    if (message && !message.includes("見つからなかった")) nonListHeight += messageLineHeight;
    if (overflowMessageText) nonListHeight += messageLineHeight;
    let availableHeightForList = finalWindowHeight - nonListHeight;
    setListVisibleHeight(Math.max(0, Math.min(itemsSectionTargetHeight, availableHeightForList)));
  } else {
    setListVisibleHeight(0);
  }
  if (typeof window !== 'undefined' && currentWindowWidth !== undefined && settingsApplied) {
    const currentAppWindow = WebviewWindow.getCurrent();
    // PhysicalSize は u32 (整数) のみ受け付けるため、スケール済みの高さを整数化します。
    currentAppWindow.setSize(new PhysicalSize(currentWindowWidth, Math.round(finalWindowHeight))).catch(() => {});
  }
}

/**
 * itemCount を計算します。
 */
export function calcItemCount(totalResultsCountFromRust: number, displayLimit: number) {
  return displayLimit === -1 ? totalResultsCountFromRust : Math.min(totalResultsCountFromRust, displayLimit);
}

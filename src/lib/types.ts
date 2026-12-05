// 型定義をまとめました。
export interface SearchResult {
  name: string;
  path: string;
  iconType?: 'file' | 'folder' | null;
}

export interface WindowSettings {
  width?: number;
  x?: number;
  y?: number;
  opacity?: number;
  displayLimit?: number;
  backgroundColor?: string; // CSSで有効な色文字列 (例: "#RRGGBB", "red")
  maxSearchHistory?: number;
  fontSize?: number; // フォントサイズ (px)
  fontFamily?: string; // フォントファミリー (CSSのfont-familyに指定できる文字列)
  fontColor?: string; // 文字色 (CSSで有効な色文字列)
  shortcut?: string; // ウィンドウの表示/非表示を切り替えるグローバルショートカット
}

export interface SearchResultSlice {
  items: SearchResult[];
  total_count: number;
}

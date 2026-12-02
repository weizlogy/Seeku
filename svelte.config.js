import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	// プリプロセッサーの詳細は https://svelte.dev/docs/kit/integrations を参照してください。
	preprocess: vitePreprocess(),

	kit: {
		// アダプターは対象環境に応じて選択します。
		// 詳細は https://svelte.dev/docs/kit/adapters を参照してください。

    // 静的サイトとして出力するため、adapter-static を使用します。
    adapter: adapter({
      // 出力先のフォルダーを指定します。
      pages: 'build',
      assets: 'build',
      fallback: 'index.html', // SPA モードにするため、メインの HTML ファイルを指定します。
      precompress: false,
      strict: true
    })
	}
};

export default config;

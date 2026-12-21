// SPDX-License-Identifier: AGPL-3.0-only

import { paraglideVitePlugin } from '@inlang/paraglide-js';
import adapter from '@sveltejs/adapter-node';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
import { formulaWorker } from './scripts/formula-worker-plugin.ts';

if (process.env.ESCARP_API_URL !== undefined) {
	throw new Error('ESCARP_API_URL is now called RHEMON_API_URL. Rename the variable.');
}

const apiProxy = { '/api': process.env.RHEMON_API_URL ?? 'http://localhost:8080' };
const SVELTE_EVENT_REPLAY_HASH = 'sha256-7dQwUgLau1NFCCGjfn9FsYptB6ZtWxJin6VohGIu20I=';

export default defineConfig({
	plugins: [
		paraglideVitePlugin({ project: './project.inlang' }),
		formulaWorker(),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			adapter: adapter(),
			csp: {
				mode: 'auto',
				directives: {
					'default-src': ['self'],
					'script-src': ['self'],
					'script-src-attr': ['unsafe-hashes', SVELTE_EVENT_REPLAY_HASH],
					'style-src': ['self'],
					'style-src-attr': ['unsafe-inline'],
					'img-src': ['self', 'data:', 'blob:'],
					'font-src': ['self'],
					'connect-src': ['self'],
					'media-src': ['self'],
					'object-src': ['none'],
					'frame-src': ['none'],
					'worker-src': ['self'],
					'base-uri': ['none'],
					'form-action': ['self'],
					'frame-ancestors': ['none']
				}
			}
		})
	],
	optimizeDeps: { include: ['temml'] },
	server: { proxy: apiProxy },
	preview: { proxy: apiProxy }
});

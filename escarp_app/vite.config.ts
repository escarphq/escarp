// SPDX-License-Identifier: AGPL-3.0-only

import { paraglideVitePlugin } from '@inlang/paraglide-js';
import adapter from '@sveltejs/adapter-node';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

if (process.env.ESCARP_API_URL !== undefined) {
	throw new Error('ESCARP_API_URL is now called RHEMON_API_URL. Rename the variable.');
}

const apiProxy = { '/api': process.env.RHEMON_API_URL ?? 'http://localhost:8080' };

export default defineConfig({
	plugins: [
		paraglideVitePlugin({ project: './project.inlang' }),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			adapter: adapter()
		})
	],
	server: { proxy: apiProxy },
	preview: { proxy: apiProxy }
});

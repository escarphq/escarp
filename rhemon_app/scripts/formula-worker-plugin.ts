// SPDX-License-Identifier: AGPL-3.0-only

import { fileURLToPath } from 'node:url';
import { build, type Plugin } from 'vite';

const MODULE_ID = 'virtual:formula-worker';
const RESOLVED_ID = `\0${MODULE_ID}`;
const ENTRY = fileURLToPath(
	new URL('../src/lib/features/formulas/formula-worker.ts', import.meta.url)
);

async function bundleWorker() {
	const result = await build({
		configFile: false,
		logLevel: 'warn',
		publicDir: false,
		ssr: { noExternal: true },
		build: {
			write: false,
			ssr: ENTRY,
			minify: true,
			rolldownOptions: { output: { format: 'cjs', codeSplitting: false } }
		}
	});
	const [chunk] = 'output' in result ? result.output : [];
	if (!chunk) throw new Error('The formula worker could not be bundled.');
	return chunk;
}

export function formulaWorker(): Plugin {
	return {
		name: 'rhemon-formula-worker',
		resolveId: (id) => (id === MODULE_ID ? RESOLVED_ID : undefined),
		async load(id) {
			if (id !== RESOLVED_ID) return undefined;
			const { code, moduleIds } = await bundleWorker();
			for (const file of moduleIds) this.addWatchFile(file);
			return `export default ${JSON.stringify(code)};`;
		}
	};
}

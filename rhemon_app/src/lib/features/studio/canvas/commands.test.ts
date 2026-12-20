// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { CommandRegistry } from '../core/commands.ts';
import { CanvasEditor } from './canvas-editor.svelte.ts';
import { createCanvasCommands } from './commands.ts';

const BROWSER_ZOOM_KEYS = ['0', '=', '+', '-'];

function createRegistry(): CommandRegistry {
	const editor = new CanvasEditor({
		schema: 1,
		root: 'article',
		nodes: { article: { type: 'article', children: [] } },
		sources: {}
	});
	return new CommandRegistry(createCanvasCommands(editor), false, () => false);
}

describe('canvas commands', () => {
	it('leave the browser zoom shortcuts to the browser', () => {
		const registry = createRegistry();
		for (const key of BROWSER_ZOOM_KEYS) {
			const stroke = {
				key,
				code: '',
				ctrlKey: true,
				metaKey: false,
				shiftKey: false,
				altKey: false
			};
			expect(registry.findByKeystroke(stroke)).toBeUndefined();
			expect(registry.findByKeystroke({ ...stroke, shiftKey: true })).toBeUndefined();
		}
	});
});

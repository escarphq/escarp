// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { SharedClipboard } from './shared-clipboard.svelte.ts';

const disconnects: (() => void)[] = [];

function openTab(): SharedClipboard {
	const clipboard = new SharedClipboard();
	disconnects.push(clipboard.connect());
	return clipboard;
}

afterEach(() => {
	for (const disconnect of disconnects.splice(0)) disconnect();
});

describe('SharedClipboard', () => {
	it('reaches open tabs and tabs that open later', async () => {
		const first = openTab();
		const second = openTab();

		first.share('elements');
		const later = openTab();

		await vi.waitFor(() =>
			expect([second.payload, later.payload]).toEqual(['elements', 'elements'])
		);
	});

	it('keeps the latest copy and ignores messages it does not know', async () => {
		const tab = openTab();
		tab.share('new');
		const channel = new BroadcastChannel('rhemon-studio-clipboard');
		const answered = new Promise((resolve) => {
			channel.onmessage = resolve;
		});

		channel.postMessage({ type: 'copied', copiedAt: 1, payload: 'old' });
		channel.postMessage({ type: 'copied', copiedAt: Infinity, payload: { roots: [] } });
		channel.postMessage('copied');
		channel.postMessage({ type: 'request' });
		await answered;
		channel.close();

		expect(tab.payload).toBe('new');
	});
});

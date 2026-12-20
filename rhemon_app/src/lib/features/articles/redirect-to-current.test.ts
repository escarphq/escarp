// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import { redirectToCurrentPath } from './redirect-to-current.ts';

function openPath(path: string) {
	return { url: new URL(path, 'https://rhemon.example'), setHeaders: vi.fn() };
}

describe('redirectToCurrentPath', () => {
	it('stays on the current address', () => {
		const event = openPath('/articles/de/berlin?from=search');

		expect(() => redirectToCurrentPath(event, '/articles/de/berlin')).not.toThrow();
		expect(event.setHeaders).not.toHaveBeenCalled();
	});

	it.each(['/articles/berlin', '/articles/DE/berlin', '/articles/en/berlin'])(
		'sends %s to the current address without storing the redirect',
		(path) => {
			const event = openPath(path);

			expect(() => redirectToCurrentPath(event, '/articles/de/berlin')).toThrow(
				expect.objectContaining({ status: 308, location: '/articles/de/berlin' })
			);
			expect(event.setHeaders).toHaveBeenCalledWith({ 'cache-control': 'no-store' });
		}
	);

	it('keeps the requested page of a history', () => {
		const event = openPath('/articles/berlin/history?cursor=abc');

		expect(() =>
			redirectToCurrentPath(event, '/articles/de/berlin/history', event.url.search)
		).toThrow(expect.objectContaining({ location: '/articles/de/berlin/history?cursor=abc' }));
	});
});

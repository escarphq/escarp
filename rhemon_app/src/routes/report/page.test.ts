// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import { load } from './+page.ts';

type LoadEvent = Parameters<typeof load>[0];

function run(url: string, body: unknown) {
	const fetch = vi.fn<typeof globalThis.fetch>(() => Promise.resolve(Response.json(body)));
	return load({ url: new URL(url), fetch } as unknown as LoadEvent);
}

describe('report page load', () => {
	it('loads the contact and prefills a same-origin address', async () => {
		const address = 'https://rhemon.example/articles/granite';

		const data = await run(`https://rhemon.example/report?address=${encodeURIComponent(address)}`, {
			email: 'reports@rhemon.example',
			url: null,
			form: false
		});

		expect(data).toEqual({
			contact: { status: 'ready', contact: { email: 'reports@rhemon.example', form: false } },
			address
		});
	});

	it('stays available when the contact is malformed', async () => {
		expect(await run('https://rhemon.example/report', 'broken')).toEqual({
			contact: { status: 'unavailable' },
			address: ''
		});
	});
});

// SPDX-License-Identifier: AGPL-3.0-only

import type { RequestEvent } from '@sveltejs/kit';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import appTemplate from './app.html?raw';

const studio = vi.hoisted(() => ({ RHEMON_STUDIO_ENABLED: false }));

vi.mock('$app/env/public', () => studio);
vi.mock('$app/env/private', () => ({ RHEMON_API_URL: 'http://api.internal:8080' }));
vi.mock('#lib/server/instance-access.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/server/instance-access.ts')>()),
	loadInstanceSettings: () => Promise.resolve({ access: 'public', registration: 'open' })
}));

const { reroute } = await import('./hooks.ts');
const { handle } = await import('./hooks.server.ts');

const ORIGIN = 'http://localhost:5173';
const STUDIO_PATHS = [
	'/studio',
	'/studio/',
	'/studio/drafts/new',
	'/studio/translate/x',
	'/%73tudio/drafts/new',
	'/stu%64io',
	'/studio/%2Fx',
	'/studio/%E0%A4%A'
];
const EDIT_PATHS = ['/edit', '/edit/', '/edit/drafts/new', '/edit/translate/x', '/%65dit/x'];
const OTHER_PATHS = [
	'/',
	'/studios',
	'/editor',
	'/edited/x',
	'/articles/edit',
	'/studio-guide',
	'/%73tudios',
	'/studio%2Fdrafts',
	'/articles/studio',
	'/help/en/studio'
];

function rerouteTo(pathname: string): string | void {
	return reroute({ url: new URL(pathname, ORIGIN), fetch }) as string | void;
}

async function openPage(pathname: string): Promise<Response> {
	const url = new URL(pathname, ORIGIN);
	const event = {
		request: new Request(url, { headers: { 'accept-language': 'en' } }),
		url,
		locals: {}
	};
	return handle({
		event: event as RequestEvent,
		resolve: async (_, options) =>
			new Response(await options?.transformPageChunk?.({ html: appTemplate, done: true }), {
				headers: { 'content-type': 'text/html' }
			})
	});
}

beforeEach(() => {
	studio.RHEMON_STUDIO_ENABLED = false;
});

describe('a disabled Studio', () => {
	it.each([...STUDIO_PATHS, ...EDIT_PATHS])('sends %s to a path without a route', (pathname) => {
		const target = rerouteTo(pathname);

		expect(target).toEqual(expect.any(String));
		expect(target).not.toMatch(/^\/(?:studio|edit)(?:\/|$)/);
	});

	it.each(OTHER_PATHS)('leaves %s alone', (pathname) => {
		expect(rerouteTo(pathname)).toBeUndefined();
	});

	it.each(['/studio/drafts/new', '/edit/drafts/new'])(
		'keeps %s out of search engines without a script notice',
		async (pathname) => {
			const response = await openPage(pathname);

			expect(response.headers.get('x-robots-tag')).toBe('noindex');
			expect(await response.text()).not.toContain('<noscript>');
		}
	);
});

describe('an enabled Studio', () => {
	beforeEach(() => {
		studio.RHEMON_STUDIO_ENABLED = true;
	});

	it.each([...STUDIO_PATHS, ...EDIT_PATHS, ...OTHER_PATHS])('routes %s normally', (pathname) => {
		expect(rerouteTo(pathname)).toBeUndefined();
	});

	it('explains that Studio needs JavaScript and is not indexed', async () => {
		const response = await openPage('/studio/drafts/new');

		expect(response.headers.get('x-robots-tag')).toBe('noindex');
		expect(await response.text()).toContain(
			'<noscript><p>Studio needs JavaScript. You can read every article without it.</p></noscript>'
		);
	});

	it('explains that the editor needs JavaScript and is not indexed', async () => {
		const response = await openPage('/edit/drafts/new');

		expect(response.headers.get('x-robots-tag')).toBe('noindex');
		expect(await response.text()).toContain(
			'<noscript><p>The editor needs JavaScript. You can read every article without it.</p></noscript>'
		);
	});

	it('leaves other pages indexable and without the notice', async () => {
		const response = await openPage('/articles/granite');

		expect(response.headers.get('x-robots-tag')).toBeNull();
		const html = await response.text();
		expect(html).not.toContain('<noscript>');
		expect(html).not.toContain('%rhemon.noscript%');
	});
});

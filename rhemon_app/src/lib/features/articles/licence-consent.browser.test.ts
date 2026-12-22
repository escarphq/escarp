// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { goto } from '$app/navigation';
import {
	ACCOUNT_NAME,
	TEST_AVATAR_COLOR,
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import ArticleLicence from './ArticleLicence.svelte';
import RevisionNotice from './RevisionNotice.svelte';

const WIDTH = 1280;
const ADDRESS = { language: 'en', slug: 'granite' };
const HEAD_REVISION_ID = '01a28e00-0000-7000-8000-000000000003';
const OLD_REVISION_ID = '01a28e00-0000-7000-8000-000000000002';
const CONFLICT_STATUS = 409;
const CREATED_STATUS = 201;
const LICENCE = { key: 'CC-BY-SA-4.0', terms_version: '1' };
const CONSENT_PATH = '/api/v1/articles/en%3Agranite/licence-consent';

const oldRevision = {
	id: OLD_REVISION_ID,
	parentId: null,
	author: { id: '0198f2d0-0000-7000-8000-000000000030', username: 'editor', kind: 'user' as const },
	summary: 'Describe the grain size',
	createdAt: '2026-11-05T09:15:00Z'
};

const restoredArticleBody = {
	id: '0198f2d0-0000-7000-8000-000000000010',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: HEAD_REVISION_ID,
		parent_id: OLD_REVISION_ID,
		author: null,
		summary: '',
		created_at: '2026-12-18T10:00:00Z',
		licence: LICENCE
	},
	document: { schema: 1, root: '0198f2d0-0000-7000-8000-000000000010', nodes: {}, sources: {} }
};

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

afterEach(async () => {
	await closePage();
	vi.mocked(goto).mockClear();
	vi.unstubAllGlobals();
});

function stubApi(consent: () => Response, restore: () => Response) {
	signInTestAccount();
	const fetch = vi.fn((path: string, init?: RequestInit) => {
		if (init?.method === 'POST') return Promise.resolve(restore());
		if (path === CONSENT_PATH) return Promise.resolve(consent());
		if (path === '/api/v1/auth/session') {
			return Promise.resolve(Response.json({ csrf_token: 'csrf-token-value' }));
		}
		if (path === '/api/v1/account') {
			return Promise.resolve(
				Response.json({
					account: {
						id: '0198f2d0-0000-7000-8000-000000000030',
						username: ACCOUNT_NAME,
						display_name: 'Ada',
						default_avatar_color: TEST_AVATAR_COLOR
					}
				})
			);
		}
		return Promise.resolve(Response.json({}));
	});
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

function requiredConsent(reason = 'missing'): Response {
	return Response.json({ required: true, licence: LICENCE, reason });
}

function givenConsent(): Response {
	return Response.json({ required: false, licence: LICENCE, reason: null });
}

function restored(): Response {
	return Response.json(restoredArticleBody, { status: CREATED_STATUS });
}

function consentConflict(): Response {
	return Response.json(
		{
			error: {
				code: 'licence_consent_required',
				message: '',
				details: { licence: LICENCE, reason: 'missing' }
			}
		},
		{ status: CONFLICT_STATUS }
	);
}

async function openRestoreDialog(): Promise<HTMLDialogElement> {
	await openPage(WIDTH, RevisionNotice, {
		address: ADDRESS,
		revision: oldRevision,
		headRevisionId: HEAD_REVISION_ID
	});
	await vi.waitFor(() =>
		expect(
			Array.from(document.querySelectorAll('button')).some(
				(button) => button.textContent.trim() === 'Restore this version'
			)
		).toBe(true)
	);
	Array.from(document.querySelectorAll('button'))
		.find((button) => button.textContent.trim() === 'Restore this version')
		?.click();
	await vi.waitFor(() => expect(query('dialog[open]')).toBeInstanceOf(HTMLDialogElement));
	return query('dialog[open]') as HTMLDialogElement;
}

function consentBox(): HTMLInputElement | null {
	return document.querySelector('dialog[open] input[name="licence-consent"]');
}

function submit(): void {
	query('dialog[open] button[type="submit"]').click();
}

function restoreBodies(fetch: ReturnType<typeof stubApi>): unknown[] {
	return fetch.mock.calls
		.filter(([, init]) => init?.method === 'POST')
		.map(([, init]) => JSON.parse(init?.body as string) as unknown);
}

describe('Licence consent when restoring', () => {
	it('asks for the licence before the first own publication in the article', async () => {
		stubApi(requiredConsent, restored);
		const dialog = await openRestoreDialog();

		await vi.waitFor(() => expect(consentBox()).toBeInstanceOf(HTMLInputElement));
		const field = consentBox()?.closest('.consent');
		expect(field?.textContent).toContain(
			'I agree that my contribution to this article is published under the Creative Commons Attribution-ShareAlike 4.0 license (CC BY-SA 4.0).'
		);
		expect(field?.textContent).toContain('Your contribution becomes public.');
		const link = field?.querySelector('a');
		expect(link?.getAttribute('href')).toBe('https://creativecommons.org/licenses/by-sa/4.0/');
		expect(link?.getAttribute('rel')).toContain('license');
		expect(link?.textContent?.trim()).toBe('Read the CC BY-SA 4.0 license (opens in a new tab)');
		expect(dialog.contains(consentBox())).toBe(true);
	});

	it('does not restore until the licence is confirmed', async () => {
		const fetch = stubApi(requiredConsent, restored);
		await openRestoreDialog();
		await vi.waitFor(() => expect(consentBox()).toBeInstanceOf(HTMLInputElement));

		submit();

		await vi.waitFor(() => expect(document.activeElement).toBe(consentBox()));
		expect(consentBox()?.getAttribute('aria-invalid')).toBe('true');
		expect(consentBox()?.closest('.consent')?.textContent).toContain(
			'Confirm the license to publish.'
		);
		expect(restoreBodies(fetch)).toEqual([]);
	});

	it('sends the confirmed licence with the restore', async () => {
		const fetch = stubApi(requiredConsent, restored);
		await openRestoreDialog();
		await vi.waitFor(() => expect(consentBox()).toBeInstanceOf(HTMLInputElement));

		consentBox()?.click();
		submit();

		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(restoreBodies(fetch)).toEqual([
			{ base_revision_id: HEAD_REVISION_ID, licence: LICENCE }
		]);
	});

	it('restores without asking again when the account already agreed', async () => {
		const fetch = stubApi(givenConsent, restored);
		await openRestoreDialog();
		await vi.waitFor(() =>
			expect(fetch.mock.calls.some(([path]) => path === CONSENT_PATH)).toBe(true)
		);

		submit();

		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(consentBox()).toBeNull();
		expect(restoreBodies(fetch)).toEqual([{ base_revision_id: HEAD_REVISION_ID }]);
	});

	it('explains changed licence terms', async () => {
		stubApi(() => requiredConsent('terms_changed'), restored);
		await openRestoreDialog();

		await vi.waitFor(() => expect(consentBox()).toBeInstanceOf(HTMLInputElement));
		expect(consentBox()?.closest('.consent')?.textContent).toContain(
			'The license terms have changed since you last confirmed them.'
		);
	});

	it('asks for the licence when the server requires it after all', async () => {
		let attempts = 0;
		const fetch = stubApi(
			() => Response.json({}, { status: 503 }),
			() => {
				attempts += 1;
				return attempts === 1 ? consentConflict() : restored();
			}
		);
		await openRestoreDialog();

		submit();

		await vi.waitFor(() => expect(document.activeElement).toBe(consentBox()));
		expect(document.querySelector('dialog[open] [role="alert"]')).toBeNull();
		expect(consentBox()?.closest('.consent')?.textContent).toContain(
			'Confirm the license to publish.'
		);

		consentBox()?.click();
		submit();

		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(restoreBodies(fetch)).toEqual([
			{ base_revision_id: HEAD_REVISION_ID },
			{ base_revision_id: HEAD_REVISION_ID, licence: LICENCE }
		]);
	});
});

describe('Article licence line', () => {
	it('names the licence of the article text and keeps media licences apart', async () => {
		signOutTestAccount();
		await openPage(WIDTH, ArticleLicence, {
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
			address: ADDRESS,
			scope: 'article' as const
		});

		const line = query('.licence');
		expect(line.textContent.replace(/\s+/g, ' ').trim()).toBe(
			'Text available under CC BY-SA 4.0. The authors are listed in the version history. Images and other media keep their own licenses, shown with each item.'
		);
		const [licence, history] = Array.from(line.querySelectorAll('a'));
		expect(licence?.getAttribute('rel')).toContain('license');
		expect(history?.getAttribute('href')).toBe('/articles/en/granite/history');
	});

	it('names the licence of a single version on revision pages', async () => {
		signOutTestAccount();
		await openPage(WIDTH, ArticleLicence, {
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
			address: ADDRESS,
			scope: 'revision' as const
		});

		expect(query('.licence').textContent).toContain(
			'The text of this version is available under CC BY-SA 4.0.'
		);
	});
});

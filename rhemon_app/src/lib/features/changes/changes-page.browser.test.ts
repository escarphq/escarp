// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import {
	closePage,
	listVisibleControls,
	openPage,
	query,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import { createChange, createChangeArticle, PARENT_ID, REVISION_ID } from '#lib/testing/changes.ts';
import ContributionsPage from '../../../routes/@[username]/contributions/+page.svelte';
import ChangesPage from '../../../routes/changes/+page.svelte';
import type { Change } from './api.ts';
import type { ChangesPageData } from './load.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const LONG_WORD = 'Pneumonoultramicroscopicsilicovolcanoconiosis'.repeat(2);

function createData(
	changes: Change[],
	query = { kind: null, language: null, bots: null, cursor: null }
) {
	const data: ChangesPageData = { query, changes: { changes, nextCursor: 'next' } };
	return { data, params: {}, form: null } as never;
}

function createEntries(): Change[] {
	return [
		createChange({
			id: 'long',
			article: createChangeArticle({ title: LONG_WORD }),
			actor: {
				id: 'actor',
				username: 'a-remarkably-long-username-that-never-breaks',
				kind: 'user'
			},
			revision: {
				...createChange().revision!,
				summary: `${LONG_WORD} ${'Corrected the melting point of the rock. '.repeat(6)}`
			}
		}),
		createChange({
			id: 'address',
			kind: 'address_changed',
			revision: null,
			details: {
				type: 'address',
				previousLanguage: 'en',
				language: 'de',
				previousSlug: LONG_WORD.toLowerCase(),
				slug: 'granit',
				reason: LONG_WORD,
				reasonRedacted: false
			}
		}),
		createChange({
			id: 'restored',
			kind: 'restored',
			createdAt: '2026-12-17T08:05:00Z',
			revision: { ...createChange().revision!, restoredFromRevisionId: PARENT_ID, id: REVISION_ID }
		})
	];
}

afterEach(closePage);

describe('recent changes page', () => {
	it.each([320, 390, 1280])('has no horizontal overflow at %i px', async (width) => {
		signOutTestAccount();
		await openPage(width, ChangesPage, createData(createEntries()));

		expect(document.documentElement.scrollWidth).toBe(width);
		const outside = listVisibleControls(query('main')).filter(({ offsetParent }) => {
			return offsetParent !== null;
		});
		for (const control of outside) {
			const { left, right } = control.getBoundingClientRect();
			expect(left, control.outerHTML).toBeGreaterThanOrEqual(0);
			expect(right, control.outerHTML).toBeLessThanOrEqual(width);
		}
	});

	it('shows the days as headings and aligns the times', async () => {
		signOutTestAccount();
		await openPage(390, ChangesPage, createData(createEntries()));

		const headings = [...document.querySelectorAll('main h2')].map((heading) =>
			heading.textContent.trim()
		);
		expect(headings).toEqual(['December 18, 2026', 'December 17, 2026']);
		const lefts = [...document.querySelectorAll<HTMLElement>('main .time')].map(
			(time) => time.getBoundingClientRect().left
		);
		expect(new Set(lefts).size).toBe(1);
	});

	it('submits the chosen filter as address parameters', async () => {
		signOutTestAccount();
		await openPage(390, ChangesPage, createData(createEntries()));
		const form = query('form.filters') as HTMLFormElement;

		await userEvent.selectOptions(query('select[name="language"]'), 'de');
		await userEvent.selectOptions(query('select[name="kind"]'), 'edited');

		expect(form.method).toBe('get');
		expect(new URLSearchParams(new FormData(form) as never).toString()).toBe(
			'language=de&kind=edited&bots='
		);
	});

	it('labels the changes of bots', async () => {
		signOutTestAccount();
		const bot = createChange({
			id: 'bot',
			actor: { id: 'bot', username: 'linkfixbot', kind: 'bot' }
		});
		await openPage(390, ChangesPage, createData([bot, ...createEntries()]));

		const labels = document.querySelectorAll('main .actor .bot-label');
		expect(labels).toHaveLength(1);
		expect(labels[0].closest('.actor')?.querySelector('a')?.getAttribute('href')).toBe(
			'/@linkfixbot'
		);
		expect(labels[0].textContent.trim()).toBe('Bot');
		expect(labels[0].querySelector('img')?.getAttribute('alt')).toBe('');
		expect(document.documentElement.scrollWidth).toBe(390);
	});

	it('submits the request to hide bots as an address parameter', async () => {
		signOutTestAccount();
		await openPage(390, ChangesPage, createData(createEntries()));
		const form = query('form.filters') as HTMLFormElement;

		await userEvent.selectOptions(query('select[name="bots"]'), 'exclude');

		expect(new URLSearchParams(new FormData(form) as never).get('bots')).toBe('exclude');
	});

	it('reflects hidden bots from the address and offers to clear it', async () => {
		signOutTestAccount();
		const filtered = { kind: null, language: null, bots: 'exclude', cursor: null } as never;
		await openPage(390, ChangesPage, createData(createEntries(), filtered));

		expect((query('select[name="bots"]') as HTMLSelectElement).value).toBe('exclude');
		expect(query('form.filters a').getAttribute('href')).toBe('/changes');
	});

	it('reflects the filter from the address and offers to clear it', async () => {
		signOutTestAccount();
		const filtered = { kind: 'restored', language: 'de', bots: null, cursor: null } as never;
		await openPage(390, ChangesPage, createData(createEntries(), filtered));

		expect((query('select[name="language"]') as HTMLSelectElement).value).toBe('de');
		expect((query('select[name="kind"]') as HTMLSelectElement).value).toBe('restored');
		expect(query('form.filters a').getAttribute('href')).toBe('/changes');
	});
});

describe('contributions page', () => {
	const profile = {
		username: 'ada',
		displayName: 'Ada Lovelace',
		biography: '',
		avatar: null,
		defaultAvatarColor: 5,
		badges: [],
		registeredAt: '2026-12-01T12:00:00Z'
	};

	it.each([320, 1280])('has no horizontal overflow at %i px', async (width) => {
		signOutTestAccount();
		const { data } = createData(createEntries()) as unknown as { data: ChangesPageData };
		await openPage(width, ContributionsPage, {
			data: { ...data, profile },
			params: { username: 'ada' },
			form: null
		} as never);

		expect(document.documentElement.scrollWidth).toBe(width);
	});

	it('links back to the profile, names the section and leaves out the user', async () => {
		signOutTestAccount();
		const { data } = createData(createEntries()) as unknown as { data: ChangesPageData };
		await openPage(390, ContributionsPage, {
			data: { ...data, profile },
			params: { username: 'ada' },
			form: null
		} as never);

		const tabs = query('.tab-bar');
		expect(tabs.querySelector('a[aria-current="page"]')?.getAttribute('href')).toBe(
			'/@ada/contributions'
		);
		expect(tabs.querySelector('a:not([aria-current])')?.getAttribute('href')).toBe('/@ada');
		expect(query('main h1').textContent).toBe('Contributions');
		expect(document.querySelector('main .actor a[href="/@ada"]')).toBeNull();
		expect(query('form.filters').getAttribute('action')).toBe('/@ada/contributions');
	});

	it('labels the contributions of a bot at its name and offers no bot filter', async () => {
		signOutTestAccount();
		const bot = {
			...profile,
			username: 'linkfixbot',
			displayName: 'Link fixer',
			badges: [
				{
					id: 'bot',
					name: 'Bot',
					description: 'Automated account operated by a developer.',
					category: 'official',
					shownWithName: true
				}
			],
			bot: {
				description: '',
				sourceUrl: null,
				owner: 'ada',
				state: 'active',
				capabilities: [],
				createdAt: null
			}
		};
		const { data } = createData(createEntries()) as unknown as { data: ChangesPageData };
		await openPage(390, ContributionsPage, {
			data: { ...data, profile: bot },
			params: { username: 'linkfixbot' },
			form: null
		} as never);

		expect(query('.profile-header .name .bot-label').textContent.trim()).toBe('Bot');
		expect(document.querySelector('select[name="bots"]')).toBeNull();
		expect(document.documentElement.scrollWidth).toBe(390);
	});
});

// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import VersionSummary from '#lib/features/comparison/VersionSummary.svelte';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import AddressHistory from './AddressHistory.svelte';
import type { RevisionAuthor, RevisionInfo, RevisionPage } from './api.ts';
import LastEdit from './LastEdit.svelte';
import NotificationEntry from '#lib/features/notifications/NotificationEntry.svelte';
import { readNotification } from '#lib/features/notifications/api.ts';
import { CHANGE_NOTIFICATION } from '#lib/testing/notifications.ts';
import RevisionHistory from './RevisionHistory.svelte';

const BOT_REVISION_ID = '01a28e00-0000-7000-8000-000000000012';
const USER_REVISION_ID = '01a28e00-0000-7000-8000-000000000011';
const NARROW_WIDTH = 390;
const WIDE_WIDTH = 1440;

const BOT: RevisionAuthor = { id: 'bot', username: 'linkfixbot', kind: 'bot' };
const USER: RevisionAuthor = { id: 'user', username: 'ada', kind: 'user' };

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

afterEach(closePage);

function createRevision(id: string, author: RevisionAuthor): RevisionInfo {
	return {
		id,
		parentId: id === BOT_REVISION_ID ? USER_REVISION_ID : null,
		author,
		summary: 'Repair two broken links in the references of the article',
		createdAt: '2026-12-18T10:00:00Z'
	};
}

const BOT_REVISION = createRevision(BOT_REVISION_ID, BOT);

async function openHistory(width: number): Promise<void> {
	signOutTestAccount();
	const page: RevisionPage = {
		headRevisionId: BOT_REVISION_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		revisions: [BOT_REVISION, createRevision(USER_REVISION_ID, USER)],
		nextCursor: null
	};
	await openPage(width, RevisionHistory, { page, isFirstPage: true });
}

function findAuthorLink(username: string): HTMLAnchorElement {
	const link = document.querySelector<HTMLAnchorElement>(`main a[href="/@${username}"]`);
	if (!link) throw new Error(`${username} is missing`);
	return link;
}

function countWord(text: string, word: string): number {
	return text.split(/\s+/).filter((part) => part === word).length;
}

describe('bot authors in the revision history', () => {
	it('labels the revision of a bot with text and leaves people unlabelled', async () => {
		await openHistory(WIDE_WIDTH);

		const botAuthor = findAuthorLink('linkfixbot').closest('.author');
		const userAuthor = findAuthorLink('ada').closest('.author');
		expect(botAuthor?.querySelector('.bot-label')?.textContent.trim()).toBe('Bot');
		expect(userAuthor?.querySelector('.bot-label')).toBeNull();
		expect(document.querySelectorAll('main .bot-label')).toHaveLength(1);
	});

	it('names the bot once for screen readers', async () => {
		await openHistory(WIDE_WIDTH);

		const label = query('main .bot-label');
		expect(label.querySelector('img')?.getAttribute('alt')).toBe('');
		expect(findAuthorLink('linkfixbot').textContent).toBe('linkfixbot');
		expect(countWord(label.closest('.author')?.textContent ?? '', 'Bot')).toBe(1);
	});

	it('keeps the label inside a narrow page', async () => {
		await openHistory(NARROW_WIDTH);

		expect(document.documentElement.scrollWidth).toBe(NARROW_WIDTH);
		expect(query('main .bot-label').getBoundingClientRect().right).toBeLessThanOrEqual(
			NARROW_WIDTH
		);
	});
});

describe('bot authors elsewhere', () => {
	it('labels the last edit of an article', async () => {
		signOutTestAccount();
		await openPage(WIDE_WIDTH, LastEdit, { revision: BOT_REVISION });

		expect(query('main').textContent).toMatch(/by linkfixbot\s*Bot/);
	});

	it('labels the author of a compared version', async () => {
		signOutTestAccount();
		await openPage(WIDE_WIDTH, VersionSummary, {
			label: 'Newer version',
			address: { language: 'en', slug: 'granite' },
			revision: BOT_REVISION,
			isCurrent: true
		});

		expect(query('.version .author .bot-label').textContent.trim()).toBe('Bot');
	});

	it('leaves the last edit of a person unlabelled', async () => {
		signOutTestAccount();
		await openPage(WIDE_WIDTH, LastEdit, { revision: createRevision(USER_REVISION_ID, USER) });

		expect(document.querySelector('main .bot-label')).toBeNull();
	});

	it('labels the bot in the address, language and text kind histories only', async () => {
		signOutTestAccount();
		const base = { createdAt: '2026-12-17T14:08:00Z' };
		const changes = [
			{
				...base,
				id: 'bot-change',
				kind: 'text_kind' as const,
				previousTextKind: 'article' as const,
				textKind: 'essay' as const,
				changedBy: BOT
			},
			{
				...base,
				id: 'user-change',
				kind: 'text_kind' as const,
				previousTextKind: 'essay' as const,
				textKind: 'article' as const,
				changedBy: USER
			}
		];
		await openPage(WIDE_WIDTH, AddressHistory, {
			address: { slug: 'granite' },
			page: { changes, nextCursor: null },
			isFirstPage: true
		});

		const items = [...document.querySelectorAll('main li')];
		expect(items).toHaveLength(2);
		expect(items[0].querySelector('.bot-label')?.textContent.trim()).toBe('Bot');
		expect(items[1].querySelector('.bot-label')).toBeNull();
	});

	it('labels the bot that caused a notification', async () => {
		signOutTestAccount();
		const notification = readNotification({
			...CHANGE_NOTIFICATION,
			actor: { ...CHANGE_NOTIFICATION.actor, kind: 'bot' }
		});
		if (!notification) throw new Error('notification is unreadable');
		await openPage(WIDE_WIDTH, NotificationEntry, { notification });

		expect(query('.sentence .bot-label').textContent.trim()).toBe('Bot');
	});
});

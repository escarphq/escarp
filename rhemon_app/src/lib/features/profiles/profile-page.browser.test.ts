// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { BadgeSummary } from '#lib/features/badges/types.ts';
import {
	ACCOUNT_NAME,
	closePage,
	openPage,
	query,
	signInAs,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import ProfilePage from '../../../routes/@[username]/+page.svelte';
import type { ProfileAvatar, PublicProfile } from './api.ts';

const NARROW_WIDTH = 320;
const WIDE_WIDTH = 1280;
const OWN_DOCUMENT_PATH = '/api/v1/account/profile/document';
const MEDIA_ID = '0198f2d0-0000-7000-8000-000000000090';
const PIXEL = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
const PRIVATE_TITLE = 'Unfinished workshop notes';
const ARABIC_BIOGRAPHY = 'أكتب عن تاريخ الخرائط.\nأراجع المصادر العربية.';

const PROFILE: PublicProfile = {
	username: ACCOUNT_NAME,
	displayName: 'Ada',
	biography: 'Collects shapes.',
	avatar: null,
	defaultAvatarColor: 0,
	registeredAt: '2026-12-01T12:00:00Z',
	badges: []
};

const AVATAR: ProfileAvatar = {
	mediaId: MEDIA_ID,
	credit: {
		author: 'Ada Example',
		license: 'CC BY-SA 4.0',
		licenseUrl: 'https://creativecommons.org/licenses/by-sa/4.0/'
	},
	variants: [{ name: 'thumbnail', url: PIXEL, width: 160, height: 160 }]
};

const BADGE_IDS = ['staff', 'moderator', 'founding_contributor', 'translator', 'widget_developer'];

const BADGES: BadgeSummary[] = BADGE_IDS.map((id) => ({
	id,
	name: id,
	description: '',
	category: 'official',
	shownWithName: true
}));

const BOT_BADGE: BadgeSummary = {
	id: 'bot',
	name: 'Bot',
	description: 'Automated account operated by a developer.',
	category: 'official',
	shownWithName: true
};

const BOT_PROFILE: Partial<PublicProfile> = {
	username: 'linkfixbot',
	displayName: 'Link fixer',
	biography: '',
	badges: [BOT_BADGE],
	bot: {
		description: 'Repairs broken links in the references of articles.',
		sourceUrl: 'https://example.org/rhemon/linkfixbot/',
		owner: 'ada',
		state: 'active',
		capabilities: [],
		createdAt: '2026-11-03T09:00:00Z'
	}
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));

async function openProfile(width: number, profile: Partial<PublicProfile> = {}): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: { profile: { ...PROFILE, ...profile }, content: { status: 'none' }, media: {} }
	});
}

function answerWithPrivateDocument(): void {
	const respond = globalThis.fetch;
	vi.stubGlobal('fetch', (input: RequestInfo | URL, init?: RequestInit) =>
		input === OWN_DOCUMENT_PATH
			? Promise.resolve(
					Response.json({ profile_document: { visibility: 'private', title: PRIVATE_TITLE } })
				)
			: respond(input, init)
	);
}

function overflowsPage(): boolean {
	return document.documentElement.scrollWidth > window.innerWidth;
}

function listOwnerActions(): string[] {
	return Array.from(document.querySelectorAll('.profile-header .actions a')).map((link) =>
		link.textContent.trim()
	);
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe('profile header', () => {
	it('keeps a long name with many badges inside a narrow page', async () => {
		await openProfile(NARROW_WIDTH, {
			displayName: 'Bartholomew Featherstonehaugh-Wriothesley-of-Upper-Slaughter-Hill',
			badges: BADGES
		});
		const header = query('.profile-header').getBoundingClientRect();

		expect(overflowsPage()).toBe(false);
		expect(document.querySelectorAll('.profile-header .badge-mark')).toHaveLength(BADGES.length);
		for (const mark of document.querySelectorAll('.profile-header .badge-mark')) {
			expect(mark.getBoundingClientRect().right).toBeLessThanOrEqual(header.right);
		}
	});

	it('shows a default avatar without a credit when there is no picture', async () => {
		await openProfile(WIDE_WIDTH);

		expect(query('.profile-header .avatar').tagName).toBe('SPAN');
		expect(document.querySelector('.profile-header .credit')).toBeNull();
	});

	it('names the creator and links the license of a picture', async () => {
		await openProfile(WIDE_WIDTH, { avatar: AVATAR });

		expect(query('.profile-header .credit').textContent).toContain('Ada Example');
		expect(query('.profile-header .credit a').getAttribute('href')).toBe(AVATAR.credit.licenseUrl);
	});

	it.each([NARROW_WIDTH, WIDE_WIDTH])(
		'aligns a right-to-left biography to the right at %i pixels',
		async (width) => {
			await openProfile(width, { biography: ARABIC_BIOGRAPHY });
			const biography = query('.profile-header .biography');

			expect(getComputedStyle(biography).direction).toBe('rtl');
			expect(getComputedStyle(query('.profile-header .name')).direction).toBe('ltr');
			expect(overflowsPage()).toBe(false);
		}
	);

	it.each([
		{ width: NARROW_WIDTH, avatarSize: 80 },
		{ width: WIDE_WIDTH, avatarSize: 104 }
	])(
		'centres avatar, name and biography as one block at $width pixels',
		async ({ width, avatarSize }) => {
			await openProfile(width, { avatar: AVATAR });
			const centre = (selector: string) => {
				const box = query(`.profile-header ${selector}`).getBoundingClientRect();
				return Math.round(box.left + box.width / 2);
			};
			const avatar = query('.profile-header .avatar').getBoundingClientRect();

			expect(avatar.width).toBe(avatarSize);
			expect(avatar.height).toBe(avatarSize);
			expect(centre('.name')).toBe(centre('.avatar'));
			expect(centre('.username')).toBe(centre('.avatar'));
			expect(centre('.biography')).toBe(centre('.avatar'));
		}
	);
});

describe('bot profile', () => {
	it('labels the name with text that screen readers hear once', async () => {
		signOutTestAccount();
		await openProfile(WIDE_WIDTH, BOT_PROFILE);

		const name = query('.profile-header h1');
		expect(name.querySelector('.bot-label')?.textContent.trim()).toBe('Bot');
		expect(name.querySelector('img[alt="Bot"]')).toBeNull();
		expect(name.textContent.match(/\bBot\b/g)).toHaveLength(1);
	});

	it('shows the description, the operator and the source', async () => {
		signOutTestAccount();
		await openProfile(WIDE_WIDTH, BOT_PROFILE);

		const header = query('.profile-header');
		expect(header.textContent).toContain('Repairs broken links in the references of articles.');
		expect(header.querySelector('.facts a[href="/@ada"]')?.textContent).toBe('ada');
		expect(header.textContent).toContain('Operated by ada');
		const source = header.querySelector<HTMLAnchorElement>(
			'a[href="https://example.org/rhemon/linkfixbot/"]'
		);
		expect(source?.textContent).toBe('example.org/rhemon/linkfixbot');
		expect(source?.rel).toContain('nofollow');
		expect(header.textContent).not.toContain('paused');
	});

	it('names the creation date instead of a join date', async () => {
		signOutTestAccount();
		await openProfile(WIDE_WIDTH, { ...BOT_PROFILE, registeredAt: '2026-12-01T09:00:00Z' });

		const facts = query('.profile-header .facts').textContent;
		expect(facts).toContain('Created in November 2026');
		expect(facts).not.toContain('Joined');
	});

	it.each([
		[[], 'Reads only and has no write access.'],
		[['articles.edit'], 'May edit articles.'],
		[['articles.create'], 'May create articles.'],
		[['articles.create', 'articles.edit'], 'May create and edit articles.']
	] as const)('states the write access of %j', async (capabilities, text) => {
		signOutTestAccount();
		await openProfile(WIDE_WIDTH, { ...BOT_PROFILE, bot: { ...BOT_PROFILE.bot!, capabilities } });

		expect(query('.profile-header .facts').textContent).toContain(text);
	});

	it.each(['disabled', 'retired'] as const)(
		'leaves out the write access of a %s bot',
		async (state) => {
			signOutTestAccount();
			await openProfile(WIDE_WIDTH, {
				...BOT_PROFILE,
				bot: { ...BOT_PROFILE.bot!, state, capabilities: ['articles.edit'] }
			});

			expect(query('.profile-header .facts').textContent).not.toContain('May edit articles.');
		}
	);

	it('says when the bot no longer works', async () => {
		signOutTestAccount();
		await openProfile(WIDE_WIDTH, {
			...BOT_PROFILE,
			bot: { ...BOT_PROFILE.bot!, state: 'retired' }
		});

		expect(query('.profile-header').textContent).toContain(
			'This bot is retired and no longer makes changes.'
		);
	});

	it.each([NARROW_WIDTH, 390])('fits a narrow page of %i pixels', async (width) => {
		signOutTestAccount();
		await openProfile(width, {
			...BOT_PROFILE,
			displayName: 'Bartholomew Featherstonehaugh-Wriothesley link repair assistant',
			bot: {
				...BOT_PROFILE.bot!,
				sourceUrl: `https://example.org/${'very-long-repository-path-'.repeat(4)}`
			}
		});

		expect(overflowsPage()).toBe(false);
		const header = query('.profile-header').getBoundingClientRect();
		expect(query('.profile-header .bot-label').getBoundingClientRect().right).toBeLessThanOrEqual(
			header.right
		);
	});
});

describe('owner actions', () => {
	it('separate the account settings from the page design', async () => {
		await openProfile(WIDE_WIDTH);
		await vi.waitFor(() =>
			expect(listOwnerActions()).toEqual(['Edit profile', 'Design profile page'])
		);
	});

	it('are hidden from other accounts and signed-out readers', async () => {
		signInAs('grace');
		await openProfile(WIDE_WIDTH);
		expect(listOwnerActions()).toEqual([]);

		await closePage();
		signOutTestAccount();
		await openProfile(WIDE_WIDTH);
		expect(listOwnerActions()).toEqual([]);
	});
});

describe('private profile document', () => {
	it('is only mentioned to its owner and never shown', async () => {
		answerWithPrivateDocument();
		await openProfile(WIDE_WIDTH);

		await vi.waitFor(() =>
			expect(query('.document-notice').textContent).toContain('Your page is private')
		);
		expect(document.querySelector('.article-document')).toBeNull();
		expect(document.body.textContent).not.toContain(PRIVATE_TITLE);
	});

	it.each([
		{ reader: 'another account', signIn: () => signInAs('grace') },
		{ reader: 'a signed-out reader', signIn: signOutTestAccount }
	])('is not revealed to $reader', async ({ signIn }) => {
		signIn();
		answerWithPrivateDocument();
		await openProfile(WIDE_WIDTH);

		expect(document.querySelector('.document-notice')).toBeNull();
		expect(document.querySelector('.article-document')).toBeNull();
		expect(document.body.textContent).not.toContain('private');
	});
});

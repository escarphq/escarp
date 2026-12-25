// SPDX-License-Identifier: AGPL-3.0-only

import '#lib/styles/base.css';
import '#lib/styles/encyclopedia.css';
import '#lib/features/simple-editor/editor.css';
import '#lib/features/studio/studio.css';
import { createRawSnippet, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { LicenceConsentState } from '#lib/features/articles/licence.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { setLocale } from '#lib/paraglide/runtime.js';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument, type DocumentType } from '../drafts/new-document.ts';
import { openDocument, type StudioTarget } from '../drafts/open-document.ts';
import { FakeMediaServer } from '../media/fake-media.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import Dialog from '../ui/Dialog.svelte';
import PublishDialog from './PublishDialog.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn(() => Promise.resolve()) }));

const PHONE = { width: 320, height: 480 };
const PHONE_WITH_KEYBOARD = { width: 320, height: 260 };
const PROBLEM_COUNT = 12;
const ROUNDING = 1;

const licence = { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' };
const required: LicenceConsentState = { required: true, licence, reason: 'missing' };

const ARTICLE: PublishedArticle = {
	id: 'article-1',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: 'revision-1',
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	},
	document: createNewDocument(generateUuidV7, 'article'),
	redactionGeneration: 0,
	translationSource: null
};

const TARGETS: [string, StudioTarget][] = [
	['a new article', { kind: 'new', id: 'new-1' }],
	['an existing article', { kind: 'article', article: ARTICLE }],
	['a profile page', { kind: 'profile' }]
];
const HOSTS = [
	['the simple editor', 'studio simple-controls'],
	['Studio', 'studio']
];

let server: FakeDraftServer;
let mounted: Record<string, unknown> | undefined;
let studioSession: StudioSession | undefined;

function createHost(className: string): HTMLElement {
	const area = document.createElement('div');
	area.dataset.area = 'encyclopedia';
	const host = document.createElement('div');
	host.className = className;
	area.append(host);
	document.body.append(area);
	return host;
}

async function openPublishDialog(target: StudioTarget, hostClass = HOSTS[0][1]) {
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: (type: DocumentType) => createNewDocument(generateUuidV7, type)
	};
	const result = await openDocument(target, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const DialogInStudio: Component = (internals) => {
		studioSession = new StudioSession({
			opening: result.opening,
			services,
			mediaApi: new FakeMediaServer(),
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(studioSession);
		return PublishDialog(internals, {});
	};
	mounted = mount(DialogInStudio, { target: createHost(hostClass), context: new Map() });
	studioSession?.renameTitle('Granite');
	studioSession?.sync.learnLicenceConsent(required);
	await vi.waitFor(() => expect(find('input[type="checkbox"]')).not.toBeNull());
	await settle();
}

function find<Found extends HTMLElement = HTMLElement>(selector: string): Found {
	const element = document.querySelector<Found>(`dialog[open] ${selector}`);
	if (!element) throw new Error(`${selector} is missing`);
	return element;
}

async function settle() {
	await document.fonts.ready;
	await new Promise(requestAnimationFrame);
	await new Promise(requestAnimationFrame);
}

function expectWithin(element: Element, container: { top: number; bottom: number }) {
	const bounds = element.getBoundingClientRect();
	expect(bounds.height).toBeGreaterThan(0);
	expect(bounds.top).toBeGreaterThanOrEqual(container.top - ROUNDING);
	expect(bounds.bottom).toBeLessThanOrEqual(container.bottom + ROUNDING);
	expect(bounds.left).toBeGreaterThanOrEqual(0);
	expect(bounds.right).toBeLessThanOrEqual(innerWidth + ROUNDING);
}

function expectFixedParts() {
	const visible = { top: 0, bottom: innerHeight };
	expectWithin(find('h2'), visible);
	for (const button of document.querySelectorAll('dialog[open] footer button')) {
		expectWithin(button, visible);
	}
	expect(document.querySelectorAll('dialog[open] footer button')).toHaveLength(2);
	const dialog = document.querySelector('dialog[open]') as HTMLDialogElement;
	expect(dialog.scrollHeight).toBeLessThanOrEqual(dialog.clientHeight + ROUNDING);
	expect(dialog.scrollWidth).toBeLessThanOrEqual(dialog.clientWidth + ROUNDING);
}

async function scrollToEnd(): Promise<HTMLElement> {
	const region = find('[data-scroll-region]');
	region.scrollTop = region.scrollHeight;
	await settle();
	return region;
}

beforeEach(() => {
	vi.stubGlobal(
		'fetch',
		vi.fn(() => Promise.resolve(new Response(null, { status: 404 })))
	);
	server = new FakeDraftServer();
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	document.body.replaceChildren();
	document.documentElement.style.fontSize = '';
	await setLocale('en', { reload: false });
	vi.unstubAllGlobals();
});

describe.each(HOSTS)('publishing from %s', (_host, hostClass) => {
	describe.each(TARGETS)('%s', (_target, target) => {
		it.each([100, 200])(
			'keeps title and actions in place at 320 x 480 px and a font size of %i%',
			async (fontSize) => {
				await page.viewport(PHONE.width, PHONE.height);
				document.documentElement.style.fontSize = `${fontSize}%`;
				await setLocale('de', { reload: false });
				await openPublishDialog(target, hostClass);

				expectFixedParts();
				const { scrollHeight, clientHeight } = find('[data-scroll-region]');
				const scrollable = scrollHeight > clientHeight + ROUNDING;
				if (scrollable) expect(getComputedStyle(find('.more')).visibility).toBe('visible');

				const region = await scrollToEnd();
				expectFixedParts();
				if (scrollable) expect(getComputedStyle(find('.more')).visibility).toBe('hidden');
				expectWithin(find('a[href*="creativecommons"]'), region.getBoundingClientRect());

				const consent = find<HTMLInputElement>('input[type="checkbox"]');
				expect(consent.checked).toBe(false);
				consent.scrollIntoView();
				expectWithin(consent, region.getBoundingClientRect());
			}
		);
	});
});

describe('the publish dialog', () => {
	it('keeps the actions above an on-screen keyboard', async () => {
		await page.viewport(PHONE_WITH_KEYBOARD.width, PHONE_WITH_KEYBOARD.height);
		await openPublishDialog({ kind: 'new', id: 'new-1' });

		expectFixedParts();
		const region = await scrollToEnd();
		expectWithin(find('a[href*="creativecommons"]'), region.getBoundingClientRect());
	});

	it('shows no hint when everything is visible', async () => {
		await page.viewport(1280, 1000);
		await openPublishDialog({ kind: 'article', article: ARTICLE });

		expectFixedParts();
		expect(document.querySelector('dialog[open] .more')).toBeNull();
	});

	it('leads to the consent when it is missing', async () => {
		await page.viewport(PHONE.width, PHONE.height);
		await openPublishDialog({ kind: 'article', article: ARTICLE });
		find('footer button[type="submit"]').click();

		const consent = find('input[type="checkbox"]');
		await vi.waitFor(() => expect(document.activeElement).toBe(consent));
		expectWithin(consent, find('[data-scroll-region]').getBoundingClientRect());
		expectFixedParts();
		expect(server.published).toHaveLength(0);
	});

	it('leads to an invalid field that is scrolled out of view', async () => {
		await page.viewport(PHONE.width, PHONE.height);
		await openPublishDialog({ kind: 'new', id: 'new-1' });
		await page.getByLabelText('Address').fill('granite');
		await scrollToEnd();
		find('footer button[type="submit"]').click();

		const language = find('select');
		await vi.waitFor(() => expect(document.activeElement).toBe(language));
		expectWithin(language, find('[data-scroll-region]').getBoundingClientRect());
	});

	it('scrolls through many problems below the fixed title', async () => {
		await page.viewport(PHONE.width, PHONE.height);
		server.diagnostics = Array.from({ length: PROBLEM_COUNT }, () => ({
			code: 'missing_alternative_text',
			location: null
		}));
		await openPublishDialog({ kind: 'article', article: ARTICLE });
		studioSession?.renameTitle('Granite and basalt');
		find('input[type="checkbox"]').click();
		find('footer button[type="submit"]').click();

		await vi.waitFor(() => expect(find('[data-result]')).toBe(document.activeElement));
		expect(find('[data-result]').querySelectorAll('li')).toHaveLength(PROBLEM_COUNT);
		expectFixedParts();
		const region = await scrollToEnd();
		expectFixedParts();
		expectWithin(find('a[href*="creativecommons"]'), region.getBoundingClientRect());
	});
});

it('leaves dialogs without fixed actions as they are', async () => {
	await page.viewport(PHONE.width, PHONE.height);
	const text = (content: string) => createRawSnippet(() => ({ render: () => `<p>${content}</p>` }));
	mounted = mount(Dialog, {
		target: createHost('studio'),
		props: {
			title: 'Rename',
			children: text('Content'),
			actions: text('Actions'),
			onclose: () => undefined
		}
	});

	await vi.waitFor(() => find('.body > .actions'));
	expect(document.querySelector('dialog[open] [data-scroll-region]')).toBeNull();
	expect(document.querySelector('dialog[open] footer')).toBeNull();
});

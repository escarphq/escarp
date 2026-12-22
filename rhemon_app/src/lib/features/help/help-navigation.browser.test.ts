// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import HelpNavigation from './HelpNavigation.svelte';
import type { HelpEntry, HelpTopic } from './types.ts';

function createEntry(slug: string, category: HelpEntry['category']): HelpEntry {
	return { kind: 'article', slug, title: slug, summary: '', category, draft: false };
}

const TOPICS: HelpTopic[] = [
	{
		category: 'getting-started',
		entries: [
			createEntry('what-is-rhemon', 'getting-started'),
			createEntry('create-an-account', 'getting-started')
		]
	},
	{ category: 'troubleshooting', entries: [createEntry('give-feedback', 'troubleshooting')] },
	{ category: 'developers', entries: [] }
];

let mounted: Record<string, unknown> | undefined;

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

function listLinks(): { text: string; current: string | null }[] {
	return [...document.querySelectorAll<HTMLAnchorElement>('.help-navigation a')].map((link) => ({
		text: link.textContent.trim(),
		current: link.getAttribute('aria-current')
	}));
}

describe('HelpNavigation', () => {
	it('lists the topics with guides and marks the current one', () => {
		mounted = mount(HelpNavigation, {
			target: document.body,
			props: { topics: TOPICS, category: 'troubleshooting' }
		});

		expect(listLinks()).toEqual([
			{ text: 'Getting Started', current: null },
			{ text: 'Troubleshooting', current: 'page' }
		]);
	});

	it('opens the topic of the current guide and marks the guide', () => {
		mounted = mount(HelpNavigation, {
			target: document.body,
			props: {
				topics: TOPICS,
				category: 'getting-started',
				entry: { kind: 'article', slug: 'create-an-account' }
			}
		});

		expect(listLinks()).toEqual([
			{ text: 'Getting Started', current: null },
			{ text: 'what-is-rhemon', current: null },
			{ text: 'create-an-account', current: 'page' },
			{ text: 'Troubleshooting', current: null }
		]);
	});

	it('folds the other topics away while a guide is open', () => {
		mounted = mount(HelpNavigation, {
			target: document.body,
			props: {
				topics: TOPICS,
				category: 'getting-started',
				entry: { kind: 'article', slug: 'create-an-account' }
			}
		});

		const folded = document.querySelector('.help-navigation details');
		expect(folded?.hasAttribute('open')).toBe(false);
		expect(folded?.textContent).toContain('Troubleshooting');
		expect(folded?.textContent).not.toContain('Getting Started');
	});

	it('keeps every topic listed on a topic page', () => {
		mounted = mount(HelpNavigation, {
			target: document.body,
			props: { topics: TOPICS, category: 'troubleshooting' }
		});

		expect(document.querySelector('.help-navigation details')).toBeNull();
	});
});

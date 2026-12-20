// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { page } from 'vitest/browser';
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import { query } from '#lib/testing/page-harness.ts';
import HelpTopicIndex from './HelpTopicIndex.svelte';
import type { HelpTopic } from './types.ts';

const LONG_WORD = 'Bestätigungsnachrichtenzustellung';
const TOPICS: HelpTopic[] = [
	{
		category: 'troubleshooting',
		entries: [
			{
				kind: 'article',
				slug: 'confirmation-email',
				title: LONG_WORD,
				summary: '',
				category: 'troubleshooting',
				draft: false
			}
		]
	}
];

let mounted: Record<string, unknown>;

afterEach(async () => {
	document.documentElement.style.fontSize = '';
	await unmount(mounted);
});

describe('HelpTopicIndex', () => {
	it.each([
		[320, '100%'],
		[320, '200%'],
		[390, '200%'],
		[1280, '100%']
	])('fits into %i px at a font size of %s', async (width, fontSize) => {
		await page.viewport(width, 800);
		document.documentElement.style.fontSize = fontSize;
		mounted = mount(HelpTopicIndex, { target: document.body, props: { topics: TOPICS } });

		const index = query('.topic-index');
		const { right: end } = index.getBoundingClientRect();
		const overflowing = [...index.querySelectorAll<HTMLElement>('*')].filter(
			(element) => element.getBoundingClientRect().right > end
		);

		expect(overflowing.map(({ textContent }) => textContent.trim())).toEqual([]);
		expect(document.documentElement.scrollWidth).toBe(width);
	});
});

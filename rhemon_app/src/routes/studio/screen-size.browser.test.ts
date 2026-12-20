// SPDX-License-Identifier: AGPL-3.0-only

import { createRawSnippet, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import StudioLayout from './+layout.svelte';

const VIEWPORT_HEIGHT = 700;
const NARROW_WIDTH = 1000;
const WIDE_WIDTH = 1280;
const EDITOR_SELECTOR = '[data-testid="editor"]';
const NOTICE_TITLE = 'Studio needs a larger screen';

let mounted: Record<string, unknown> | undefined;

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

async function openStudio(width: number): Promise<void> {
	await page.viewport(width, VIEWPORT_HEIGHT);
	const children = createRawSnippet(() => ({
		render: () => '<div data-testid="editor"><button type="button">Publish</button></div>'
	}));
	mounted = mount(StudioLayout, {
		target: document.body,
		props: { params: {}, data: {}, children }
	});
}

function findNoticeHeading(): HTMLElement | null {
	return document.querySelector<HTMLElement>('main h1');
}

describe('the Studio screen size notice', () => {
	it('replaces the editor on a narrow screen', async () => {
		await openStudio(NARROW_WIDTH);

		await vi.waitFor(() => expect(findNoticeHeading()?.textContent).toBe(NOTICE_TITLE));
		expect(document.querySelector(EDITOR_SELECTOR)).toBeNull();
		expect(document.querySelector('main')?.getAttribute('aria-labelledby')).toBe(
			findNoticeHeading()?.id
		);
		expect(document.querySelector('main a')?.getAttribute('href')).toBe('/');
		await vi.waitFor(() => expect(document.activeElement).toBe(findNoticeHeading()));
	});

	it('shows only the editor on a wide screen', async () => {
		await openStudio(WIDE_WIDTH);

		expect(document.querySelector(EDITOR_SELECTOR)).not.toBeNull();
		expect(findNoticeHeading()).toBeNull();
	});

	it('keeps the editor but makes it inert when the window gets narrow', async () => {
		await openStudio(WIDE_WIDTH);
		const editor = document.querySelector<HTMLElement>(EDITOR_SELECTOR);

		await page.viewport(NARROW_WIDTH, VIEWPORT_HEIGHT);

		await vi.waitFor(() => expect(findNoticeHeading()).not.toBeNull());
		expect(document.querySelector(EDITOR_SELECTOR)).toBe(editor);
		expect(editor?.closest('[inert]')).not.toBeNull();
		expect(document.querySelector('main')?.textContent).toContain('Your changes are kept.');
		await vi.waitFor(() => expect(document.activeElement).toBe(findNoticeHeading()));

		await page.viewport(WIDE_WIDTH, VIEWPORT_HEIGHT);

		await vi.waitFor(() => expect(findNoticeHeading()).toBeNull());
		expect(editor?.closest('[inert]')).toBeNull();
	});
});

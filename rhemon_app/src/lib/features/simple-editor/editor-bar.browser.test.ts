// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { setLocale } from '#lib/paraglide/runtime.js';
import { closePage, listVisibleControls, query } from '#lib/testing/page-harness.ts';
import { page as pageState } from '#lib/testing/page-state.ts';
import { createFlowArticle } from './fixtures.ts';
import { DESKTOP_WIDTH, EditorHarness, findField, PHONE_WIDTH } from './testing.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const MAX_BAR_HEIGHT_REM = 6.25;
const SMALLEST_TARGET = 24;
const VIEWPORT_HEIGHT = 500;
const SOURCE = '0198f2d0-0000-7000-8000-0000000000aa';

beforeEach(() => {
	pageState.route.id = '/edit/[article]';
});

afterEach(async () => {
	await closePage();
	await setLocale('en', { reload: false });
});

async function openFlowArticle(width: number) {
	const document = {
		...createFlowArticle(),
		sources: { [SOURCE]: { csl: { type: 'book', title: 'Rocks' } } }
	};
	await new EditorHarness().openArticle(document, width);
	await page.viewport(width, VIEWPORT_HEIGHT);
}

function readBar(): DOMRect {
	return query('.editor-header').getBoundingClientRect();
}

it('stays compact and in view while the article scrolls', async () => {
	await openFlowArticle(DESKTOP_WIDTH);
	const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);

	expect(readBar().height).toBeLessThanOrEqual(MAX_BAR_HEIGHT_REM * rem);
	scrollTo(0, document.documentElement.scrollHeight);
	await vi.waitFor(() => expect(scrollY).toBeGreaterThan(0));
	expect(readBar().top).toBe(0);
	expect(query('.editor-header').textContent).toContain('Granite');
	expect(document.querySelectorAll('main')).toHaveLength(1);
	expect(document.querySelectorAll('h1')).toHaveLength(1);
});

it.each(['en', 'de'] as const)('keeps every control reachable at 320 px in %s', async (locale) => {
	await setLocale(locale, { reload: false });
	await openFlowArticle(PHONE_WIDTH);

	const controls = listVisibleControls(query('.editor-header')).map((control) =>
		control.getBoundingClientRect()
	);
	expect(controls.length).toBeGreaterThan(10);
	for (const { left, right, width, height } of controls) {
		expect(left).toBeGreaterThanOrEqual(0);
		expect(right).toBeLessThanOrEqual(PHONE_WIDTH);
		expect(width).toBeGreaterThanOrEqual(SMALLEST_TARGET);
		expect(height).toBeGreaterThanOrEqual(SMALLEST_TARGET);
	}
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);

	scrollTo(0, document.documentElement.scrollHeight);
	await vi.waitFor(() => expect(scrollY).toBeGreaterThan(0));
	const tools = query('[role="toolbar"]').getBoundingClientRect();
	expect(tools.top).toBeGreaterThanOrEqual(0);
	expect(tools.bottom).toBeLessThanOrEqual(readBar().bottom);
});

it('marks the preview and hides the formatting tools in it', async () => {
	await openFlowArticle(DESKTOP_WIDTH);
	await page.getByRole('button', { name: 'Preview' }).click();

	await expect
		.element(page.getByText('This is how the article looks once you publish it.'))
		.toBeVisible();
	expect(document.querySelector('[role="toolbar"]')).toBeNull();
	await page.getByRole('button', { name: 'Edit', exact: true }).click();
	await expect.element(page.getByRole('toolbar', { name: 'Formatting' })).toBeVisible();
});

it('leads from the contents to a section without hiding it behind the bar', async () => {
	await openFlowArticle(DESKTOP_WIDTH);
	const contents = page.getByRole('navigation', { name: 'Contents' });
	expect(
		contents
			.getByRole('button')
			.elements()
			.map((entry) => entry.textContent?.trim())
	).toEqual(['Origin', 'Depth', 'Age', 'Use']);
	await contents.getByRole('button', { name: 'Age' }).click();

	await vi.waitFor(() => {
		const heading = query('[data-row-key="age-heading"]').getBoundingClientRect();
		expect(heading.top).toBeGreaterThanOrEqual(readBar().bottom);
		expect(heading.bottom).toBeLessThanOrEqual(innerHeight);
	});
});

it('offers to cite a source only while the cursor is in a text', async () => {
	await openFlowArticle(DESKTOP_WIDTH);
	const cite = page.getByRole('button', { name: 'Cite source: Rocks' });
	await expect.element(cite).toHaveAttribute('aria-disabled', 'true');

	findField('use-text').focus();
	await expect.element(cite).not.toHaveAttribute('aria-disabled');
	await cite.click();
	await expect.element(page.getByRole('checkbox', { name: 'Rocks' })).toBeChecked();
	await userEvent.keyboard('{Escape}');
	await cite.click();
	await page.getByRole('button', { name: 'Insert citation' }).click();
	await vi.waitFor(() => expect(query('.simple-field.editing').textContent).toContain('[1]'));
	findField('title').focus();
	await vi.waitFor(() => expect(query('[data-source]').textContent).toContain('cited once'));
});

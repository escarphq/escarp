// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import { query } from '#lib/testing/page-harness.ts';
import ThemeMenu from './ThemeMenu.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const onchange = vi.fn();

let mounted: Record<string, unknown>;
let header: HTMLElement;

function trigger(): HTMLElement {
	return query('.trigger');
}

function menu(): HTMLElement {
	return query('[role="menu"]');
}

function focusedName(): string | undefined {
	return document.activeElement?.textContent.trim();
}

beforeEach(async () => {
	await page.viewport(320, 600);
	header = document.createElement('div');
	header.style.cssText =
		'position: absolute; inset: 16px 16px auto; display: flex; justify-content: end';
	document.body.append(header);
	mounted = mount(ThemeMenu, { target: header, props: { value: 'light', onchange } });
});

afterEach(async () => {
	await unmount(mounted);
	header.remove();
	onchange.mockClear();
});

describe('ThemeMenu', () => {
	it('names the current theme and marks it in the menu', async () => {
		const button = page.getByRole('button', { name: 'Appearance: Light' });
		await expect.element(button).toHaveAttribute('aria-expanded', 'false');

		await button.click();

		await expect.element(button).toHaveAttribute('aria-expanded', 'true');
		const items = page.getByRole('menuitemradio').elements();
		expect(items.map((item) => [item.textContent.trim(), item.ariaChecked])).toEqual([
			['System', 'false'],
			['Light', 'true'],
			['Dark', 'false']
		]);
	});

	it.each(['{Enter}', ' ', '{ArrowDown}'])('opens with %s on the current theme', async (key) => {
		trigger().focus();

		await userEvent.keyboard(key);

		await vi.waitFor(() => expect(focusedName()).toBe('Light'));
		expect(menu().hidden).toBe(false);
	});

	it('is operated with the arrow keys', async () => {
		trigger().focus();
		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(focusedName()).toBe('Light'));

		await userEvent.keyboard('{ArrowDown}');
		expect(focusedName()).toBe('Dark');
		await userEvent.keyboard('{ArrowDown}');
		expect(focusedName()).toBe('System');
		await userEvent.keyboard('{ArrowUp}');
		expect(focusedName()).toBe('Dark');
		await userEvent.keyboard('{Enter}');

		expect(onchange).toHaveBeenCalledExactlyOnceWith('dark');
		expect(menu().hidden).toBe(true);
		expect(document.activeElement).toBe(trigger());
	});

	it('closes with Escape and Tab', async () => {
		trigger().focus();
		await userEvent.keyboard('{ArrowUp}');
		await vi.waitFor(() => expect(focusedName()).toBe('Dark'));
		await userEvent.keyboard('{Escape}');
		expect(menu().hidden).toBe(true);
		expect(document.activeElement).toBe(trigger());

		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(focusedName()).toBe('Light'));
		await userEvent.keyboard('{Tab}');
		expect(menu().hidden).toBe(true);
		expect(onchange).not.toHaveBeenCalled();
	});

	it('opens below its button inside a narrow window', async () => {
		await page.elementLocator(trigger()).click();

		const list = menu().getBoundingClientRect();
		expect(list.top).toBeGreaterThanOrEqual(trigger().getBoundingClientRect().bottom);
		expect(list.left).toBeGreaterThanOrEqual(0);
		expect(list.right).toBeLessThanOrEqual(320);
		expect(document.documentElement.scrollWidth).toBe(320);
	});
});

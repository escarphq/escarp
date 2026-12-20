// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import { chooseLocale } from '#lib/i18n/locale-navigation.ts';
import { query, receivesPointerAtCenter } from '#lib/testing/page-harness.ts';
import LanguageMenu from './LanguageMenu.svelte';

const CONTROL_HEIGHT = 40;
const { ADDITIONAL_LANGUAGES, LONG_NAME, SINGLE_LINE_NAMES, UNBROKEN_NAME } = vi.hoisted(() => ({
	ADDITIONAL_LANGUAGES: 40,
	SINGLE_LINE_NAMES: ['Português (Brasil)', 'Schwiizertüütsch', 'Bahasa Indonesia'],
	LONG_NAME: 'A language whose own name is far longer than any button in the footer',
	UNBROKEN_NAME: 'Donaudampfschifffahrtsgesellschaftssprache'
}));

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('#lib/i18n/locale-navigation.ts', () => ({ chooseLocale: vi.fn() }));
vi.mock('#lib/i18n/languages.ts', () => ({
	INTERFACE_LANGUAGES: [
		{ locale: 'de', name: 'Deutsch', direction: 'ltr' },
		{ locale: 'en', name: 'English', direction: 'ltr' },
		{ locale: 'ar', name: 'العربية', direction: 'rtl' },
		...Array.from({ length: ADDITIONAL_LANGUAGES }, (_, index) => ({
			locale: `x-${index}`,
			name: [LONG_NAME, UNBROKEN_NAME, ...SINGLE_LINE_NAMES][index] ?? `Language ${index}`,
			direction: 'ltr'
		}))
	]
}));

let mounted: Record<string, unknown>;
let footer: HTMLElement;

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
	footer = document.createElement('div');
	footer.style.cssText = 'position: absolute; inset: auto 16px 16px; display: flex';
	document.body.append(footer);
	mounted = mount(LanguageMenu, { target: footer });
});

afterEach(async () => {
	await unmount(mounted);
	footer.remove();
	vi.mocked(chooseLocale).mockClear();
});

describe('LanguageMenu', () => {
	it.each([320, 768, 1280])('shows real language names on one line at %i px', async (width) => {
		await page.viewport(width, 600);
		await page.elementLocator(trigger()).click();

		for (const name of SINGLE_LINE_NAMES) {
			const option = page.getByRole('menuitemradio', { name }).element();
			expect(option.getBoundingClientRect().height, name).toBe(CONTROL_HEIGHT);
		}
	});

	it('names the current language and describes its state', async () => {
		const button = page.getByRole('button', { name: 'Language: English' });
		await expect.element(button).toHaveAttribute('aria-expanded', 'false');

		await button.click();

		await expect.element(button).toHaveAttribute('aria-expanded', 'true');
		await expect
			.element(page.getByRole('menuitemradio', { name: 'English' }))
			.toHaveAttribute('aria-checked', 'true');
		expect(menu().querySelectorAll('[aria-checked="true"]')).toHaveLength(1);
		const arabic = page.getByRole('menuitemradio', { name: 'العربية' });
		await expect.element(arabic).toHaveAttribute('lang', 'ar');
		await expect.element(arabic).toHaveAttribute('dir', 'rtl');
	});

	it('is operated with the keyboard', async () => {
		trigger().focus();
		await userEvent.keyboard('{Enter}');
		await vi.waitFor(() => expect(focusedName()).toBe('English'));

		await userEvent.keyboard('{ArrowDown}');
		expect(focusedName()).toBe('العربية');
		await userEvent.keyboard('{End}');
		expect(focusedName()).toBe(`Language ${ADDITIONAL_LANGUAGES - 1}`);
		await userEvent.keyboard('{ArrowDown}');
		expect(focusedName()).toBe('Deutsch');
		await userEvent.keyboard('{ArrowUp}');
		expect(focusedName()).toBe(`Language ${ADDITIONAL_LANGUAGES - 1}`);
		await userEvent.keyboard('{Home}{Enter}');

		expect(chooseLocale).toHaveBeenCalledExactlyOnceWith('de');
		expect(menu().hidden).toBe(true);
		expect(document.activeElement).toBe(trigger());
	});

	it('closes with Escape, Tab, the button and a click outside', async () => {
		trigger().focus();
		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(focusedName()).toBe('English'));
		await userEvent.keyboard('{Escape}');
		expect(menu().hidden).toBe(true);
		expect(document.activeElement).toBe(trigger());

		await userEvent.keyboard('{ArrowUp}');
		await vi.waitFor(() => expect(focusedName()).toBe(`Language ${ADDITIONAL_LANGUAGES - 1}`));
		await userEvent.keyboard('{Tab}');
		expect(menu().hidden).toBe(true);

		await page.elementLocator(trigger()).click();
		expect(menu().hidden).toBe(false);
		await page.elementLocator(trigger()).click();
		expect(menu().hidden).toBe(true);

		await page.elementLocator(trigger()).click();
		await userEvent.click(document.documentElement, { position: { x: 5, y: 5 } });
		expect(menu().hidden).toBe(true);
	});

	it('stays inside a small window with many languages and long names', async () => {
		await page.viewport(320, 256);
		await page.elementLocator(trigger()).click();

		const { left, right, top } = menu().getBoundingClientRect();
		expect(left).toBeGreaterThanOrEqual(0);
		expect(right).toBeLessThanOrEqual(320);
		expect(top).toBeGreaterThanOrEqual(0);
		expect(menu().scrollWidth).toBe(menu().clientWidth);
		expect(document.documentElement.scrollWidth).toBe(320);

		await userEvent.keyboard('{End}');
		expect(receivesPointerAtCenter(document.activeElement as HTMLElement)).toBe(true);
	});
});

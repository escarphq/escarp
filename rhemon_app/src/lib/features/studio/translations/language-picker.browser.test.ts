// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import LanguagePicker from './LanguagePicker.svelte';

const ALREADY_AVAILABLE = 'Already available';
const ORIGINAL = 'Original';

const onchange = vi.fn<(language: string | undefined) => void>();
const field = page.getByRole('combobox', { name: 'Translate into' });
const list = page.getByRole('listbox');
const german = page.getByRole('option', { name: 'German Deutsch', exact: true });

let dialog: HTMLDialogElement;
let mounted: Record<string, unknown> | undefined;
let state: SvelteMap<string, string | undefined>;

function mountPicker(unavailable: ReadonlyMap<string, string> = new Map(), hint?: string) {
	mounted = mount(LanguagePicker, {
		target: dialog,
		props: {
			label: 'Translate into',
			get value() {
				return state.get('value');
			},
			unavailable,
			hint,
			onchange: (language: string | undefined) => {
				onchange(language);
				state.set('value', language);
			}
		}
	});
}

function readFieldValue(): string {
	const input = field.element() as HTMLInputElement;
	return input.value;
}

beforeEach(() => {
	onchange.mockReset();
	state = new SvelteMap();
	dialog = document.createElement('dialog');
	document.body.append(dialog);
	dialog.showModal();
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	dialog.close();
	dialog.remove();
});

describe('searching for a language', () => {
	it('finds a language by its native name', async () => {
		mountPicker();
		await field.fill('deutsch');
		await expect.element(german).toBeVisible();
	});

	it('finds a language by its code', async () => {
		mountPicker();
		await field.fill('de');
		await expect.element(german).toBeVisible();
		await expect.element(page.getByRole('option').first()).toMatchTextContent(/^German/);
	});

	it('shows every language when the field is opened without a search', async () => {
		mountPicker();
		await field.click();
		await expect.element(list).toBeVisible();
		await expect.element(german).toBeInTheDocument();
	});

	it('says when nothing matches', async () => {
		mountPicker();
		await field.fill('zzzz');
		await expect.element(page.getByText('No language matches “zzzz”.')).toBeVisible();
		await expect.element(page.getByRole('option')).not.toBeInTheDocument();
	});
});

describe('choosing a language', () => {
	it('chooses with the mouse', async () => {
		mountPicker();
		await field.fill('deutsch');
		await german.click();
		expect(onchange).toHaveBeenLastCalledWith('de');
		await expect.element(list).not.toBeInTheDocument();
		await expect.element(field).toHaveValue('German');
		await expect.element(field).toHaveFocus();
	});

	it('chooses the first match with Enter', async () => {
		mountPicker();
		await field.fill('de');
		await userEvent.keyboard('{Enter}');
		expect(onchange).toHaveBeenLastCalledWith('de');
		await expect.element(list).not.toBeInTheDocument();
		await expect.element(field).toHaveValue('German');
	});

	it('moves with the arrow keys before choosing', async () => {
		mountPicker();
		await field.fill('fr');
		const first = page.getByRole('option').first();
		await expect.element(first).toHaveAttribute('aria-selected', 'true');
		await userEvent.keyboard('{ArrowDown}');
		await expect.element(first).toHaveAttribute('aria-selected', 'false');
		await userEvent.keyboard('{Enter}');
		expect(onchange).toHaveBeenLastCalledWith(expect.stringMatching(/^fr-/));
	});

	it('opens the list with ArrowDown on a closed field', async () => {
		mountPicker();
		await field.click();
		await userEvent.keyboard('{Escape}');
		await expect.element(list).not.toBeInTheDocument();
		await userEvent.keyboard('{ArrowDown}');
		await expect.element(list).toBeVisible();
	});

	it('closes the list with Escape and keeps the surrounding dialog open', async () => {
		mountPicker();
		await field.fill('deutsch');
		await expect.element(list).toBeVisible();
		await userEvent.keyboard('{Escape}');
		await expect.element(list).not.toBeInTheDocument();
		expect(dialog.open).toBe(true);
		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() => expect(dialog.open).toBe(false));
	});
});

describe('unavailable languages', () => {
	const unavailable = new Map([
		['de', ALREADY_AVAILABLE],
		['en', ORIGINAL]
	]);
	const unavailableGerman = page.getByRole('option', {
		name: new RegExp(`^German\\s*${ALREADY_AVAILABLE}$`)
	});

	it('announces why a language cannot be chosen', async () => {
		mountPicker(unavailable);
		await field.fill('de');
		await expect.element(unavailableGerman).toHaveAttribute('aria-disabled', 'true');
		await expect.element(german).not.toBeInTheDocument();
		await expect
			.element(page.getByRole('option', { name: /^Austrian German/ }))
			.toHaveAttribute('aria-disabled', 'false');
	});

	it('ignores a click on an unavailable language', async () => {
		mountPicker(unavailable);
		await field.fill('de');
		await unavailableGerman.click({ force: true });
		expect(onchange).not.toHaveBeenCalledWith('de');
		await expect.element(list).toBeVisible();
	});

	it('skips unavailable languages with the keyboard', async () => {
		mountPicker(unavailable);
		await field.fill('de');
		await expect.element(unavailableGerman).toHaveAttribute('aria-selected', 'false');
		await userEvent.keyboard('{Enter}');
		expect(onchange).toHaveBeenLastCalledWith(expect.not.stringMatching(/^de$/));
		expect(onchange).toHaveBeenLastCalledWith(expect.stringMatching(/^de-/));
	});

	it('chooses nothing with Enter when every match is unavailable', async () => {
		mountPicker(new Map([['es-419', ALREADY_AVAILABLE]]));
		await field.fill('es-419');
		await expect.element(page.getByRole('option')).toHaveAttribute('aria-disabled', 'true');
		await expect.element(field).not.toHaveAttribute('aria-activedescendant');
		await userEvent.keyboard('{ArrowDown}{Enter}');
		expect(onchange).not.toHaveBeenCalledWith('es-419');
		await expect.element(list).toBeVisible();
	});
});

describe('the text in the field', () => {
	it('clears the choice when typing after it', async () => {
		mountPicker();
		await field.fill('deutsch');
		await german.click();
		await expect.element(field).toHaveValue('German');
		await field.fill('Germa');
		expect(onchange).toHaveBeenLastCalledWith(undefined);
		await expect.element(list).toBeVisible();
		await expect.element(field).toHaveValue('Germa');
	});

	it('restores the chosen name when leaving the field', async () => {
		mountPicker();
		await field.fill('deutsch');
		await german.click();
		await field.click();
		await expect.element(list).toBeVisible();
		await userEvent.tab();
		await expect.element(list).not.toBeInTheDocument();
		await vi.waitFor(() => expect(readFieldValue()).toBe('German'));
	});

	it('drops unfinished text when leaving the field', async () => {
		mountPicker();
		await field.fill('deut');
		await userEvent.tab();
		await expect.element(list).not.toBeInTheDocument();
		await vi.waitFor(() => expect(readFieldValue()).toBe(''));
	});
});

describe('accessibility relations', () => {
	it('labels the combobox and relates it to the list and the active option', async () => {
		mountPicker(new Map(), 'Already available in French.');
		const input = field.element() as HTMLInputElement;
		await expect.element(field).toHaveAttribute('aria-expanded', 'false');
		await expect.element(field).toHaveAttribute('aria-autocomplete', 'list');
		await expect.element(field).not.toHaveAttribute('aria-activedescendant');
		await expect.element(field).toHaveAccessibleDescription('Already available in French.');

		await field.fill('deutsch');
		await expect.element(field).toHaveAttribute('aria-expanded', 'true');
		const listbox = list.element();
		expect(input.getAttribute('aria-controls')).toBe(listbox.id);
		expect(listbox.getAttribute('aria-label')).toBe('Translate into');
		const activeId = input.getAttribute('aria-activedescendant');
		const active = activeId === null ? null : document.getElementById(activeId);
		expect(active).not.toBeNull();
		expect(listbox.contains(active)).toBe(true);
		expect(active?.getAttribute('aria-selected')).toBe('true');
		expect(active?.getAttribute('role')).toBe('option');
	});
});

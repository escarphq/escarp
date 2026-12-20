// SPDX-License-Identifier: AGPL-3.0-only

import { MediaQuery } from 'svelte/reactivity';

export type StudioTheme = 'dark' | 'light';
export type StudioThemePreference = StudioTheme | 'system';

const THEME_STORAGE_KEY = 'rhemon-studio-theme';
const DARK_SCHEME_QUERY = '(prefers-color-scheme: dark)';

export function readStoredTheme(): StudioThemePreference {
	try {
		const stored = localStorage.getItem(THEME_STORAGE_KEY);
		return stored === 'light' || stored === 'dark' ? stored : 'system';
	} catch {
		return 'system';
	}
}

export function storeTheme(preference: StudioThemePreference) {
	try {
		if (preference === 'system') localStorage.removeItem(THEME_STORAGE_KEY);
		else localStorage.setItem(THEME_STORAGE_KEY, preference);
	} catch (error) {
		console.warn('The Studio theme could not be stored.', error);
	}
}

export class SystemColorScheme {
	readonly #prefersDark = new MediaQuery(DARK_SCHEME_QUERY, true);

	resolve(preference: StudioThemePreference): StudioTheme {
		if (preference !== 'system') return preference;
		return this.#prefersDark.current ? 'dark' : 'light';
	}
}

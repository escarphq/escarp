// SPDX-License-Identifier: AGPL-3.0-only

export type StudioTheme = 'dark' | 'light';

const THEME_STORAGE_KEY = 'escarp-studio-theme';

export function readStoredTheme(): StudioTheme {
	try {
		return localStorage.getItem(THEME_STORAGE_KEY) === 'light' ? 'light' : 'dark';
	} catch {
		return 'dark';
	}
}

export function storeTheme(theme: StudioTheme) {
	try {
		localStorage.setItem(THEME_STORAGE_KEY, theme);
	} catch (error) {
		console.warn('The Studio theme could not be stored.', error);
	}
}

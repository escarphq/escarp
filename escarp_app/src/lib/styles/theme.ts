// SPDX-License-Identifier: AGPL-3.0-only

export const THEME_PREFERENCES = ['system', 'light', 'dark'] as const;

export type ThemePreference = (typeof THEME_PREFERENCES)[number];

// Must match the inline script in src/app.html, which applies the theme before first paint.
export const THEME_STORAGE_KEY = 'escarp-theme';

export function isThemePreference(value: unknown): value is ThemePreference {
	return THEME_PREFERENCES.some((preference) => preference === value);
}

export function readThemePreference(root: HTMLElement): ThemePreference {
	const theme = root.dataset.theme;
	return isThemePreference(theme) ? theme : 'system';
}

export function applyThemePreference(root: HTMLElement, preference: ThemePreference): void {
	if (preference === 'system') {
		delete root.dataset.theme;
	} else {
		root.dataset.theme = preference;
	}
}

export function persistThemePreference(preference: ThemePreference): void {
	try {
		if (preference === 'system') {
			localStorage.removeItem(THEME_STORAGE_KEY);
		} else {
			localStorage.setItem(THEME_STORAGE_KEY, preference);
		}
	} catch (error) {
		console.warn('Theme preference could not be stored.', error);
	}
}

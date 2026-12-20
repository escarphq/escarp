// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it } from 'vitest';
import { readStoredTheme, storeTheme, SystemColorScheme } from './studio-theme.ts';

afterEach(() => localStorage.clear());

describe('studio theme', () => {
	it('follows the system until the author picks a theme', () => {
		const scheme = new SystemColorScheme();
		const system = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
		expect(readStoredTheme()).toBe('system');
		expect(scheme.resolve(readStoredTheme())).toBe(system);

		storeTheme('light');
		expect(scheme.resolve(readStoredTheme())).toBe('light');
		storeTheme('system');
		expect(readStoredTheme()).toBe('system');
	});
});

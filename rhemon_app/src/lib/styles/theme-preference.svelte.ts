// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import {
	applyThemePreference,
	persistThemePreference,
	readThemePreference,
	type ThemePreference
} from './theme.ts';

export class ThemePreferenceState {
	current = $state<ThemePreference>('system');

	load(): void {
		this.current = readThemePreference(document.documentElement);
	}

	select(preference: ThemePreference): void {
		this.current = preference;
		applyThemePreference(document.documentElement, preference);
		persistThemePreference(preference);
	}
}

export const [getThemePreference, setThemePreference] = createContext<ThemePreferenceState>();

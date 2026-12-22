// SPDX-License-Identifier: AGPL-3.0-only

import Monitor from '@lucide/svelte/icons/monitor';
import Moon from '@lucide/svelte/icons/moon';
import Sun from '@lucide/svelte/icons/sun';
import { m } from '#lib/paraglide/messages.js';
import type { ThemePreference } from '#lib/styles/theme.ts';
import type { ChoiceIcon } from './choice-menu.ts';

interface ThemeOption {
	label: () => string;
	icon: ChoiceIcon;
}

export const THEME_OPTIONS: Record<ThemePreference, ThemeOption> = {
	system: { label: m.theme_system, icon: Monitor },
	light: { label: m.theme_light, icon: Sun },
	dark: { label: m.theme_dark, icon: Moon }
};

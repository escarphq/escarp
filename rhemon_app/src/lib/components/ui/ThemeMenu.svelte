<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import SunMoon from '@lucide/svelte/icons/sun-moon';
	import { m } from '#lib/paraglide/messages.js';
	import { THEME_PREFERENCES, type ThemePreference } from '#lib/styles/theme.ts';
	import ChoiceMenu from './ChoiceMenu.svelte';
	import { THEME_OPTIONS } from './theme-options.ts';

	interface Props {
		value: ThemePreference;
		onchange: (value: ThemePreference) => void;
	}

	let { value, onchange }: Props = $props();

	const choices = THEME_PREFERENCES.map((preference) => ({
		value: preference,
		label: THEME_OPTIONS[preference].label(),
		icon: THEME_OPTIONS[preference].icon
	}));
</script>

<ChoiceMenu
	class="theme-menu"
	label={m.theme_label()}
	triggerLabel={`${m.theme_label()}: ${THEME_OPTIONS[value].label()}`}
	{choices}
	current={value}
	icon={SunMoon}
	placement="below"
	onselect={onchange}
/>

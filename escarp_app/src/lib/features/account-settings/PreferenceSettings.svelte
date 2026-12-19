<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import LanguageSelector from '#lib/components/ui/LanguageSelector.svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';
	import PreferenceRow from './PreferenceRow.svelte';
	import SettingsPanel from './SettingsPanel.svelte';

	const theme = getThemePreference();

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
	}
</script>

<SettingsPanel
	title={m.settings_preferences_title()}
	description={m.settings_preferences_description()}
>
	<div class="preferences">
		<PreferenceRow title={m.theme_label()} description={m.settings_preferences_theme()}>
			<ThemeSelector value={theme.current} onchange={selectTheme} showLabels />
		</PreferenceRow>
		<PreferenceRow title={m.language_label()} description={m.settings_preferences_language()}>
			<LanguageSelector />
		</PreferenceRow>
	</div>
</SettingsPanel>

<style>
	.preferences {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>

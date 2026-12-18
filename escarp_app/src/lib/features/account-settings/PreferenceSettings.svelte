<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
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
	title="Preferences"
	description="Preferences apply to this browser and are not stored with your account."
>
	<div class="preferences">
		<PreferenceRow
			title="Theme"
			description="Use a light or dark appearance, or follow your system setting."
		>
			<ThemeSelector value={theme.current} onchange={selectTheme} showLabels />
		</PreferenceRow>
	</div>
</SettingsPanel>

<style>
	.preferences {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>

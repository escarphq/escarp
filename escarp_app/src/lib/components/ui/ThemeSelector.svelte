<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { isThemePreference, THEME_PREFERENCES, type ThemePreference } from '#lib/styles/theme.ts';

	interface Props {
		value?: ThemePreference;
		onchange?: (value: ThemePreference) => void;
		label?: string;
	}

	const THEME_LABELS: Record<ThemePreference, string> = {
		system: 'System',
		light: 'Hell',
		dark: 'Dunkel'
	};

	const id = $props.id();

	let { value = $bindable('system'), onchange, label = 'Farbschema' }: Props = $props();

	function selectTheme(event: Event & { currentTarget: HTMLSelectElement }) {
		const selected = event.currentTarget.value;
		if (!isThemePreference(selected)) return;
		value = selected;
		onchange?.(selected);
	}
</script>

<div class="theme-selector">
	<label for={id}>{label}</label>
	<select {id} {value} onchange={selectTheme}>
		{#each THEME_PREFERENCES as preference (preference)}
			<option value={preference}>{THEME_LABELS[preference]}</option>
		{/each}
	</select>
</div>

<style>
	.theme-selector {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
	}

	label {
		font-weight: var(--font-weight-medium);
	}

	select {
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		cursor: pointer;
	}
</style>

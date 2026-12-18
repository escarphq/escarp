<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Monitor, Moon, Sun } from '@lucide/svelte';
	import type { Component } from 'svelte';
	import { THEME_PREFERENCES, type ThemePreference } from '#lib/styles/theme.ts';

	interface Props {
		value?: ThemePreference;
		onchange?: (value: ThemePreference) => void;
		label?: string;
		showLabels?: boolean;
	}

	interface ThemeOption {
		label: string;
		icon: Component<{ class?: string; 'aria-hidden'?: boolean | 'true' | 'false' }>;
	}

	const THEME_OPTIONS: Record<ThemePreference, ThemeOption> = {
		system: { label: 'System', icon: Monitor },
		light: { label: 'Light', icon: Sun },
		dark: { label: 'Dark', icon: Moon }
	};

	const name = $props.id();

	let {
		value = $bindable('system'),
		onchange,
		label = 'Theme',
		showLabels = false
	}: Props = $props();

	function selectTheme(preference: ThemePreference) {
		value = preference;
		onchange?.(preference);
	}
</script>

<fieldset class="theme-selector">
	<legend class="visually-hidden">{label}</legend>
	{#each THEME_PREFERENCES as preference (preference)}
		{@const { label: optionLabel, icon: Icon } = THEME_OPTIONS[preference]}
		<label
			class={['option', { labelled: showLabels }]}
			title={showLabels ? undefined : optionLabel}
		>
			<input
				type="radio"
				{name}
				value={preference}
				checked={value === preference}
				onchange={() => selectTheme(preference)}
			/>
			<Icon class="option-icon" aria-hidden="true" />
			<span class={{ 'visually-hidden': !showLabels }}>{optionLabel}</span>
		</label>
	{/each}
</fieldset>

<style>
	.theme-selector {
		display: inline-flex;
		gap: var(--space-1);
		min-inline-size: 0;
		margin: 0;
		padding: var(--space-1);
		border: none;
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	.option {
		position: relative;
		display: grid;
		place-items: center;
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		color: var(--color-text-muted);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	.labelled {
		display: inline-flex;
		gap: var(--space-2);
		inline-size: auto;
		padding-inline: var(--space-3);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.option:hover {
		color: var(--color-text);
	}

	.option:has(input:checked) {
		border-color: var(--color-control-border);
		background-color: var(--color-surface);
		color: var(--color-text);
	}

	.option:has(input:focus-visible) {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thin);
	}

	input {
		position: absolute;
		inset: 0;
		margin: 0;
		opacity: 0;
		cursor: pointer;
	}

	.option :global(.option-icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>

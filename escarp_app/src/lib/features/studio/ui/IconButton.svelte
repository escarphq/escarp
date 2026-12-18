<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import type { StudioIcon } from './icon.ts';
	import { tooltip, type TooltipPlacement } from './tooltip.ts';

	interface Props extends Omit<HTMLButtonAttributes, 'disabled'> {
		label: string;
		icon: StudioIcon;
		shortcut?: string;
		active?: boolean;
		pressed?: boolean;
		disabled?: boolean;
		reason?: string;
		size?: 'md' | 'sm';
		placement?: TooltipPlacement;
	}

	let {
		label,
		icon: Icon,
		shortcut,
		active = false,
		pressed,
		disabled = false,
		reason,
		size = 'md',
		placement = 'bottom',
		onclick,
		class: className,
		...rest
	}: Props = $props();

	const tip = $derived({ label, shortcut, detail: disabled ? reason : undefined });
</script>

<button
	type="button"
	class={['icon-button', size, { active }, className]}
	aria-label={label}
	aria-pressed={pressed}
	aria-disabled={disabled || undefined}
	aria-keyshortcuts={shortcut}
	{@attach tooltip(tip, placement)}
	onclick={(event) => {
		if (!disabled) onclick?.(event);
	}}
	{...rest}
>
	<Icon class="studio-icon" aria-hidden="true" />
</button>

<style>
	.icon-button {
		display: inline-grid;
		place-items: center;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border-radius: var(--studio-radius);
		color: var(--studio-text-muted);
		transition:
			background-color var(--studio-duration) linear,
			color var(--studio-duration) linear;
	}

	.sm {
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
	}

	.sm :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.icon-button:hover:not([aria-disabled]) {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.icon-button:active:not([aria-disabled]) {
		background-color: var(--studio-pressed);
	}

	.icon-button[aria-pressed='true'] {
		background-color: var(--studio-raised);
		color: var(--studio-text);
	}

	.active,
	.active:hover:not([aria-disabled]) {
		background-color: var(--studio-pressed);
		color: var(--studio-accent-text);
	}

	.icon-button[aria-disabled] {
		color: var(--studio-text-disabled);
	}
</style>

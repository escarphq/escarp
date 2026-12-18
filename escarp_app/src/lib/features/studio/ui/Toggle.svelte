<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tooltip } from './tooltip.ts';

	interface Props {
		label: string;
		checked: boolean;
		disabled?: boolean;
		reason?: string;
		onchange?: (checked: boolean) => void;
	}

	let { label, checked, disabled = false, reason, onchange }: Props = $props();
</script>

<button
	type="button"
	class="toggle"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	aria-disabled={disabled || undefined}
	{@attach tooltip(disabled && reason ? { label, detail: reason } : undefined)}
	onclick={() => {
		if (!disabled) onchange?.(!checked);
	}}
>
	<span class="thumb"></span>
</button>

<style>
	.toggle {
		position: relative;
		flex: none;
		inline-size: 1.75rem;
		block-size: 1rem;
		border-radius: var(--radius-full);
		background-color: var(--studio-pressed);
		transition: background-color var(--studio-duration) linear;
	}

	.thumb {
		position: absolute;
		inset-block-start: 0.125rem;
		inset-inline-start: 0.125rem;
		inline-size: 0.75rem;
		block-size: 0.75rem;
		border-radius: var(--radius-full);
		background-color: var(--studio-text-muted);
		transition:
			transform var(--studio-duration) var(--easing-standard),
			background-color var(--studio-duration) linear;
	}

	.toggle[aria-checked='true'] {
		background-color: var(--studio-accent);
	}

	.toggle[aria-checked='true'] .thumb {
		background-color: var(--studio-on-accent);
		transform: translateX(0.75rem);
	}

	.toggle:hover:not([aria-disabled], [aria-checked='true']) .thumb {
		background-color: var(--studio-text);
	}

	.toggle[aria-disabled] {
		background-color: transparent;
		box-shadow: inset 0 0 0 1px var(--studio-border-strong);
	}

	.toggle[aria-disabled] .thumb {
		background-color: var(--studio-text-disabled);
	}
</style>

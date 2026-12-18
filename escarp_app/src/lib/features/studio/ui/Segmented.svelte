<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Value extends string">
	import type { StudioIcon } from './icon.ts';
	import { tooltip } from './tooltip.ts';

	interface Option {
		value: Value;
		label: string;
		icon?: StudioIcon;
		shortcut?: string;
		disabled?: boolean;
		reason?: string;
	}

	interface Props {
		label: string;
		options: readonly Option[];
		value: Value | undefined;
		iconOnly?: boolean;
		disabled?: boolean;
		reason?: string;
		onchange?: (value: Value) => void;
	}

	let {
		label,
		options,
		value,
		iconOnly = false,
		disabled = false,
		reason,
		onchange
	}: Props = $props();
</script>

<div class={['segmented', { disabled }]} role="radiogroup" aria-label={label}>
	{#each options as option (option.value)}
		{@const optionDisabled = disabled || option.disabled}
		<button
			type="button"
			role="radio"
			class="segment"
			aria-checked={value === option.value}
			aria-label={iconOnly ? option.label : undefined}
			aria-disabled={optionDisabled || undefined}
			{@attach tooltip(
				iconOnly || optionDisabled
					? {
							label: option.label,
							shortcut: option.shortcut,
							detail: optionDisabled ? (option.reason ?? reason) : undefined
						}
					: undefined
			)}
			onclick={() => {
				if (!optionDisabled) onchange?.(option.value);
			}}
		>
			{#if option.icon}
				<option.icon class="studio-icon" aria-hidden="true" />
			{/if}
			{#if !iconOnly}
				<span>{option.label}</span>
			{/if}
		</button>
	{/each}
</div>

<style>
	.segmented {
		display: flex;
		gap: 1px;
		min-inline-size: 0;
		padding: 1px;
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
	}

	.segment {
		display: inline-flex;
		flex: 1;
		align-items: center;
		justify-content: center;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
		block-size: calc(var(--studio-control-height) - 2px);
		padding-inline: var(--studio-gap-3);
		border-radius: calc(var(--studio-radius) - 1px);
		color: var(--studio-text-muted);
		white-space: nowrap;
	}

	.segment :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.segment:hover:not([aria-disabled]) {
		color: var(--studio-text);
	}

	.segment[aria-checked='true'] {
		background-color: var(--studio-pressed);
		color: var(--studio-text);
	}

	.segment[aria-disabled] {
		color: var(--studio-text-disabled);
	}
</style>

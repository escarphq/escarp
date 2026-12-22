<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { Swatch } from '#lib/features/documents/types.ts';
	import { formatHex } from '../inspector/fill.ts';
	import { tooltip } from '../ui/tooltip.ts';

	interface Props {
		label: string;
		swatches: readonly Swatch[];
		onpick: (color: string) => void;
	}

	let { label, swatches, onpick }: Props = $props();
</script>

<ul class="picks" aria-label={m.studio_palette_picks({ label })}>
	{#each swatches as swatch (swatch.id)}
		<li>
			<button
				type="button"
				class="pick"
				style:--swatch-fill={swatch.color}
				aria-label={m.studio_palette_apply({ color: swatch.name ?? formatHex(swatch.color) })}
				{@attach tooltip(swatch.name ?? formatHex(swatch.color))}
				onclick={() => onpick(swatch.color)}
			></button>
		</li>
	{/each}
</ul>

<style>
	.picks {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.pick {
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
		padding: 0;
		border: 1px solid var(--studio-border-strong);
		border-radius: var(--studio-radius);
		background:
			linear-gradient(var(--swatch-fill), var(--swatch-fill)),
			repeating-conic-gradient(var(--studio-raised) 0 25%, var(--studio-panel) 0 50%) 0 0 / 0.5rem
				0.5rem;
		cursor: pointer;
	}

	.pick:focus-visible {
		outline: var(--focus-ring-width) solid var(--color-focus-ring);
		outline-offset: 1px;
	}
</style>

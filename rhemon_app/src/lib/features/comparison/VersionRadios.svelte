<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { VersionSelection } from '#lib/features/articles/address.ts';
	import type { RevisionInfo } from '#lib/features/articles/api.ts';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { canBeSelected, type VersionSide } from './selection.ts';

	interface Props {
		revision: RevisionInfo;
		headRevisionId: string;
		selection: VersionSelection;
		sides?: readonly VersionSide[];
		onselect: (side: VersionSide, id: string) => void;
	}

	let { revision, headRevisionId, selection, sides = ['from', 'to'], onselect }: Props = $props();

	const date = $derived(formatRevisionTimestamp(revision.createdAt));
</script>

{#snippet radio(side: VersionSide, label: string)}
	{#if sides.includes(side) && canBeSelected(side, revision, headRevisionId)}
		<label class={side}>
			<input
				type="radio"
				name={side}
				value={revision.id}
				checked={selection[side] === revision.id}
				onchange={() => onselect(side, revision.id)}
			/>
			<span class="visually-hidden">{label}</span>
		</label>
	{/if}
{/snippet}

<div class="radios">
	{@render radio('from', m.comparison_choose_older({ date }))}
	{@render radio('to', m.comparison_choose_newer({ date }))}
</div>

<style>
	.radios {
		display: grid;
		grid-template-columns: repeat(2, var(--size-version-choice));
	}

	label {
		position: relative;
		display: grid;
		place-items: center;
		grid-row: 1;
		min-block-size: var(--space-5);
		cursor: pointer;
	}

	.from {
		grid-column: 1;
	}

	.to {
		grid-column: 2;
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import ActionLabel from './ActionLabel.svelte';
	import type { ElementChange } from './change-groups.ts';
	import ChangeContent from './ChangeContent.svelte';
	import type { SourceTitles } from './content-details.ts';
	import { describeElement } from './labels.ts';

	interface Props {
		element: ElementChange;
		language: string;
		sourceTitles: SourceTitles;
		media: DocumentMedia;
	}

	let { element, language, sourceTitles, media }: Props = $props();

	const shown = $derived(
		element.changes.length > 1
			? element.changes.filter(({ aspect }) => aspect !== 'structure')
			: element.changes
	);
	const isEmptyContainer = $derived(
		element.nodeType === 'section' && element.changes.every(({ aspect }) => aspect === 'node')
	);
</script>

<li>
	<h4>
		{describeElement(element.changes[0])}
		{#each element.changes as change (change.id)}
			<ActionLabel {change} />
		{/each}
	</h4>
	{#if !isEmptyContainer}
		{#each shown as change (change.id)}
			<ChangeContent {change} {language} {sourceTitles} {media} />
		{/each}
	{/if}
</li>

<style>
	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
		padding-block: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h4 {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-sm);
	}
</style>

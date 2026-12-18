<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listFactEntries, toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import PanelSection from '../ui/PanelSection.svelte';

	interface Props {
		node: DocumentNode;
	}

	let { node }: Props = $props();

	const entries = $derived(listFactEntries(node.entries));
</script>

<PanelSection
	title="Entries"
	note="Key facts are edited with the text editor. Entries are shown in reading order."
>
	{#if entries.length > 0}
		<dl class="facts">
			{#each entries as entry, index (index)}
				<dt>{toPlainText(entry.label)}</dt>
				<dd>{toPlainText(entry.value)}</dd>
			{/each}
		</dl>
	{:else}
		<p class="empty">No entries</p>
	{/if}
</PanelSection>

<style>
	.facts {
		display: grid;
		grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
		margin: 0;
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		line-height: var(--line-height-snug);
	}

	dt,
	dd {
		margin: 0;
		padding: var(--studio-gap-3) var(--studio-gap-4);
		overflow-wrap: anywhere;
	}

	dt {
		color: var(--studio-text-muted);
	}

	dt:not(:first-of-type),
	dt:not(:first-of-type) + dd {
		border-block-start: 1px solid var(--studio-border);
	}

	.empty {
		color: var(--studio-text-subtle);
	}
</style>

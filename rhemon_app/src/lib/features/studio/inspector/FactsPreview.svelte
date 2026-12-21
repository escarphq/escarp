<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
	title={m.studio_facts_entries()}
	badge={entries.length > 0 ? entries.length : undefined}
>
	{#if entries.length > 0}
		<dl class="facts">
			{#each entries as entry, index (index)}
				<div class="entry">
					<dt>{toPlainText(entry.label)}</dt>
					<dd>{toPlainText(entry.value)}</dd>
				</div>
			{/each}
		</dl>
	{:else}
		<p class="note">{m.studio_facts_none()}</p>
	{/if}
	<p class="note">{m.studio_facts_read_only()}</p>
</PanelSection>

<style>
	.facts {
		display: grid;
		margin: 0;
		line-height: var(--line-height-snug);
	}

	.entry {
		display: grid;
		grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
		gap: var(--studio-gap-4);
		padding-block: var(--studio-gap-3);
	}

	.entry:first-child {
		padding-block-start: 0;
	}

	.entry + .entry {
		border-block-start: 1px solid var(--studio-border);
	}

	dt {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		overflow-wrap: anywhere;
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

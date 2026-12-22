<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ActionLabel from './ActionLabel.svelte';
	import type { Change } from './api.ts';
	import {
		createSectionAnchor,
		groupChanges,
		listShownElements,
		SOURCE_CHANGES_ANCHOR
	} from './change-groups.ts';
	import { collectSourceTitles } from './content-details.ts';
	import ElementChangeEntry from './ElementChangeEntry.svelte';
	import LayoutChanges from './LayoutChanges.svelte';
	import SectionTitle from './SectionTitle.svelte';
	import SourceChangeEntry from './SourceChangeEntry.svelte';

	interface Props {
		changes: readonly Change[];
		language: string;
		media: DocumentMedia;
	}

	let { changes, language, media }: Props = $props();

	const groups = $derived(groupChanges(changes));
	const sourceTitles = $derived(collectSourceTitles(changes));
	const onlyLayout = $derived(groups.sections.length === 0 && groups.sources.length === 0);
</script>

{#if onlyLayout}
	<p class="note">{m.comparison_text_unchanged()}</p>
{/if}
{#each groups.sections as group (group.key)}
	{@const elements = listShownElements(group)}
	<section id={createSectionAnchor(group)}>
		<h3>
			<SectionTitle section={group.section} {language} />
			{#if group.sectionChange}
				<ActionLabel change={group.sectionChange} />
			{/if}
		</h3>
		{#if elements.length > 0}
			<ul>
				{#each elements as element (element.key)}
					<ElementChangeEntry {element} {language} {sourceTitles} {media} />
				{/each}
			</ul>
		{/if}
	</section>
{/each}
{#if groups.sources.length > 0}
	<section id={SOURCE_CHANGES_ANCHOR}>
		<h3>{m.comparison_sources_title()}</h3>
		<ul>
			{#each groups.sources as change (change.id)}
				<SourceChangeEntry {change} />
			{/each}
		</ul>
	</section>
{/if}
{#if groups.layout.length > 0}
	<LayoutChanges changes={groups.layout} />
{/if}

<style>
	section {
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-md);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	ul {
		padding: 0;
		list-style: none;
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>

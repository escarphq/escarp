<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ActionLabel from './ActionLabel.svelte';
	import type { Change, SectionReference } from './api.ts';
	import { groupChanges } from './change-groups.ts';
	import { collectSourceTitles } from './content-details.ts';
	import ElementChangeEntry from './ElementChangeEntry.svelte';
	import LayoutChanges from './LayoutChanges.svelte';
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

{#snippet sectionTitle(section: SectionReference | null)}
	{#if section === null}
		{m.comparison_section_start()}
	{:else if section.title.trim() === ''}
		{m.comparison_section_untitled()}
	{:else}
		<span lang={language} dir={getContentDirection(language)}>{section.title}</span>
	{/if}
{/snippet}

{#if onlyLayout}
	<p class="note">{m.comparison_text_unchanged()}</p>
{/if}
{#each groups.sections as group (group.key)}
	<section>
		<h3>
			{@render sectionTitle(group.section)}
			{#if group.sectionChange}
				<ActionLabel change={group.sectionChange} />
			{/if}
		</h3>
		<ul>
			{#each group.elements as element (element.key)}
				<ElementChangeEntry {element} {language} {sourceTitles} {media} />
			{/each}
		</ul>
	</section>
{/each}
{#if groups.sources.length > 0}
	<section>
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
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	h3 {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-lg);
		overflow-wrap: anywhere;
	}

	h3 > span {
		min-inline-size: 0;
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.note {
		color: var(--color-text-muted);
	}
</style>

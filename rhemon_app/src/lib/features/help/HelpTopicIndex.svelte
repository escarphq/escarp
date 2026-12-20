<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { localizedListFormat } from '#lib/i18n/formatting.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { HELP_CATEGORIES } from './categories.ts';
	import HelpEntryLink from './HelpEntryLink.svelte';
	import { resolveHelpCategoryPath } from './links.ts';

	import type { HelpTopic } from './types.ts';

	interface Props {
		topics: HelpTopic[];
	}

	const PREVIEWED_ENTRIES = 4;

	const titleListFormat = localizedListFormat({ type: 'conjunction' });

	let { topics }: Props = $props();

	const availableTopics = $derived(topics.filter(({ entries }) => entries.length > 0));
	const plannedTitles = $derived(
		topics
			.filter(({ entries }) => entries.length === 0)
			.map(({ category }) => HELP_CATEGORIES[category].title())
	);
</script>

<div class="topic-index">
	{#each availableTopics as { category, entries } (category)}
		{@const { title, description, icon: Icon } = HELP_CATEGORIES[category]}
		<section aria-labelledby="topic-{category}">
			<Icon class="topic-icon" aria-hidden="true" />
			<div class="topic">
				<h2 id="topic-{category}"><a href={resolveHelpCategoryPath(category)}>{title()}</a></h2>
				<p>{description()}</p>
				<ul>
					{#each entries.slice(0, PREVIEWED_ENTRIES) as entry (entry.slug)}
						<li><HelpEntryLink {entry} /></li>
					{/each}
				</ul>
			</div>
		</section>
	{/each}
</div>

{#if plannedTitles.length > 0}
	<p class="planned">
		{m.help_planned_topics({ titles: titleListFormat().format(plannedTitles) })}
	</p>
{/if}

<style>
	.topic-index {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(19rem, 100%), 1fr));
		column-gap: var(--space-6);
	}

	section {
		display: grid;
		grid-template-columns: var(--size-icon-lg) minmax(0, 1fr);
		gap: var(--space-3);
		align-content: start;
		padding-block: var(--space-5) var(--space-6);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	section :global(.topic-icon) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
		color: var(--color-brand-text);
	}

	.topic {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		overflow-wrap: anywhere;
		hyphens: auto;
		hyphenate-limit-chars: 12 4 4;
	}

	h2 {
		font-size: var(--font-size-lg);
	}

	h2 a {
		color: var(--color-text);
		text-decoration: none;
	}

	h2 a:hover {
		text-decoration: underline;
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin-block-start: var(--space-2);
		padding: 0;
		list-style: none;
		line-height: var(--line-height-snug);
	}

	.planned {
		max-inline-size: var(--measure-reading);
		padding-block-start: var(--space-4);
	}

	@media (width < 48rem) {
		section {
			padding-block: var(--space-4) var(--space-5);
		}
	}
</style>

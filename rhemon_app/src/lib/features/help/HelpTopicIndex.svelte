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
		{@const { title, description } = HELP_CATEGORIES[category]}
		<section aria-labelledby="topic-{category}">
			<h2 id="topic-{category}"><a href={resolveHelpCategoryPath(category)}>{title()}</a></h2>
			<div class="topic">
				<p>{description()}</p>
				<ul>
					{#each entries.slice(0, PREVIEWED_ENTRIES) as entry (entry.slug)}
						<li><HelpEntryLink {entry} /></li>
					{/each}
				</ul>
			</div>
		</section>
	{/each}
	{#if plannedTitles.length > 0}
		<p class="planned">
			{m.help_planned_topics({ titles: titleListFormat().format(plannedTitles) })}
		</p>
	{/if}
</div>

<style>
	.topic-index {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1) var(--gap-margin-column);
		padding-block: var(--space-3) var(--space-4);
		overflow-wrap: anywhere;
		hyphens: auto;
		hyphenate-limit-chars: 12 4 4;
	}

	section + section {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-md);
		line-height: var(--line-height-snug);
	}

	h2 a {
		color: var(--color-text);
		text-decoration: none;
	}

	h2 a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.topic {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		max-inline-size: var(--measure-reading);
		columns: 2 16rem;
		column-gap: var(--space-6);
		padding: 0;
		list-style: none;
		line-height: var(--line-height-snug);
	}

	li {
		padding-block: var(--space-1);
		break-inside: avoid;
	}

	.planned {
		max-inline-size: var(--measure-reading);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	@container help-page (width >= 64rem) {
		section {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
		}

		.planned {
			margin-inline-start: calc(var(--size-margin-column) + var(--gap-margin-column));
		}
	}
</style>

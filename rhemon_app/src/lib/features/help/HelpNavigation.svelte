<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { HELP_CATEGORIES, type HelpCategorySlug } from './categories.ts';
	import { resolveHelpCategoryPath, resolveHelpEntryPath } from './links.ts';

	import type { HelpEntry, HelpTopic } from './types.ts';

	interface Props {
		topics: HelpTopic[];
		category?: HelpCategorySlug;
		entry?: Pick<HelpEntry, 'kind' | 'slug'>;
		untitled?: boolean;
	}

	let { topics, category, entry, untitled = false }: Props = $props();

	const id = $props.id();

	const availableTopics = $derived(topics.filter(({ entries }) => entries.length > 0));

	const currentTopic = $derived(availableTopics.find((topic) => topic.category === category));
	const otherTopics = $derived(availableTopics.filter((topic) => topic !== currentTopic));

	function isCurrentEntry({ kind, slug }: HelpEntry): boolean {
		return entry?.kind === kind && entry.slug === slug;
	}
</script>

{#snippet topicItem(topic: HelpTopic)}
	{@const current = topic.category === category}
	<li>
		<a
			href={resolveHelpCategoryPath(topic.category)}
			aria-current={current && !entry ? 'page' : undefined}
			class={{ open: current && entry }}
		>
			{HELP_CATEGORIES[topic.category].title()}
		</a>
		{#if current && entry}
			<ul>
				{#each topic.entries as listed (`${listed.kind}/${listed.slug}`)}
					<li>
						<a
							href={resolveHelpEntryPath(listed)}
							aria-current={isCurrentEntry(listed) ? 'page' : undefined}
						>
							{listed.title}
						</a>
					</li>
				{/each}
			</ul>
		{/if}
	</li>
{/snippet}

<nav
	class="help-navigation"
	aria-label={untitled ? m.help_topics() : undefined}
	aria-labelledby={untitled ? undefined : `${id}-topics`}
>
	{#if !untitled}<h2 id="{id}-topics">{m.help_topics()}</h2>{/if}
	{#if currentTopic && entry}
		<ul>{@render topicItem(currentTopic)}</ul>
		{#if otherTopics.length > 0}
			<details>
				<summary>{m.help_other_topics()}</summary>
				<ul>
					{#each otherTopics as topic (topic.category)}
						{@render topicItem(topic)}
					{/each}
				</ul>
			</details>
		{/if}
	{:else}
		<ul>
			{#each availableTopics as topic (topic.category)}
				{@render topicItem(topic)}
			{/each}
		</ul>
	{/if}
</nav>

<style>
	.help-navigation {
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
		font-size: var(--font-size-sm);
	}

	h2 {
		margin-block-end: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-normal);
	}

	details {
		margin-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	summary {
		min-block-size: var(--size-control-sm);
		padding-block: var(--space-1);
		color: var(--color-text-muted);
		cursor: pointer;
	}

	summary:hover {
		color: var(--color-accent);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	ul ul {
		margin-block-end: var(--space-1);
		padding-inline-start: var(--space-3);
	}

	a {
		position: relative;
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		line-height: var(--line-height-snug);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	ul ul a {
		padding-block: var(--space-1);
		color: var(--color-text-muted);
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.open {
		font-weight: var(--font-weight-medium);
	}

	a[aria-current='page'] {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		text-decoration: none;
	}

	a[aria-current='page']::before {
		position: absolute;
		inset-block: var(--space-1);
		inset-inline-start: calc(-1 * var(--space-3));
		inline-size: var(--size-place-marker);
		background-color: var(--color-place);
		content: '';
	}

	ul ul a[aria-current='page']::before {
		inset-inline-start: calc(-2 * var(--space-3));
	}

	@media (forced-colors: active) {
		a[aria-current='page']::before {
			background-color: Highlight;
		}
	}
</style>

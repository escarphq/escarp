<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { HELP_CATEGORIES } from './categories.ts';
	import HelpEntryList from './HelpEntryList.svelte';
	import HelpPage from './HelpPage.svelte';
	import { resolveHelpCategoryPath } from './links.ts';

	import type { HelpTopic } from './types.ts';

	interface Props {
		topic: HelpTopic;
		topics: HelpTopic[];
		notice?: Snippet;
	}

	let { topic, topics, notice }: Props = $props();

	const category = $derived(HELP_CATEGORIES[topic.category]);
	const Icon = $derived(category.icon);
	const otherTopics = $derived(
		topics.filter(({ category, entries }) => category !== topic.category && entries.length > 0)
	);
</script>

<HelpPage title={category.title()} description={category.description()}>
	<div class="topic-page">
		<div class="main">
			<header>
				<Icon class="topic-icon" aria-hidden="true" />
				<h1>{category.title()}</h1>
				<p>{category.description()}</p>
			</header>
			{@render notice?.()}
			<HelpEntryList entries={topic.entries} />
		</div>
		<nav aria-labelledby="other-topics">
			<h2 id="other-topics">{m.help_other_topics()}</h2>
			<ul>
				{#each otherTopics as { category } (category)}
					<li>
						<a href={resolveHelpCategoryPath(category)}>{HELP_CATEGORIES[category].title()}</a>
					</li>
				{/each}
			</ul>
		</nav>
	</div>
</HelpPage>

<style>
	.topic-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7);
	}

	.main {
		display: grid;
		gap: var(--space-5);
		align-content: start;
		max-inline-size: var(--size-settings-content);
	}

	header {
		display: grid;
		gap: var(--space-2);
	}

	header :global(.topic-icon) {
		inline-size: var(--space-6);
		block-size: var(--space-6);
		color: var(--color-brand-text);
	}

	h1 {
		font-size: var(--font-size-title);
		letter-spacing: var(--letter-spacing-tight);
	}

	header p {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
	}

	nav {
		align-self: start;
		font-size: var(--font-size-sm);
	}

	h2 {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		margin-block-start: var(--space-2);
		padding: 0;
		list-style: none;
	}

	nav a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		text-decoration: none;
	}

	nav a:hover {
		text-decoration: underline;
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}

	@media (width >= 64rem) {
		.topic-page {
			grid-template-columns: minmax(0, 1fr) var(--size-settings-navigation);
		}
	}
</style>

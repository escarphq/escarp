<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import { HELP_CATEGORIES } from './categories.ts';
	import HelpColumns from './HelpColumns.svelte';
	import HelpEntryList from './HelpEntryList.svelte';
	import HelpNavigation from './HelpNavigation.svelte';
	import HelpPage from './HelpPage.svelte';

	import type { HelpTopic } from './types.ts';

	interface Props {
		topic: HelpTopic;
		topics: HelpTopic[];
		notice?: Snippet;
	}

	let { topic, topics, notice }: Props = $props();

	const category = $derived(HELP_CATEGORIES[topic.category]);
</script>

{#snippet navigation()}
	<HelpNavigation {topics} category={topic.category} />
{/snippet}

<HelpPage title={category.title()} description={category.description()}>
	<HelpColumns {navigation}>
		<PageHeading title={category.title()} lead={category.description()} />
		{@render notice?.()}
		{#if topic.entries.length > 0}
			<div class="entries"><HelpEntryList entries={topic.entries} /></div>
		{/if}
	</HelpColumns>
</HelpPage>

<style>
	.entries {
		max-inline-size: var(--measure-reading);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}
</style>

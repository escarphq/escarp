<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import HelpTopicIndex from '#lib/features/help/HelpTopicIndex.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HelpPage description={HELP_MESSAGES.description}>
	<div class="intro">
		<h1>{HELP_MESSAGES.home.heading}</h1>
		<SearchForm variant="prominent" action="/help/search" label={HELP_MESSAGES.search.label} />
	</div>
	<HelpTopicIndex topics={data.topics} />
</HelpPage>

<style>
	.intro {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
		max-inline-size: 44rem;
		padding-block: var(--space-5) var(--space-6);
	}

	h1 {
		font-size: var(--font-size-4xl);
		letter-spacing: var(--letter-spacing-tight);
	}

	@media (width < 48rem) {
		.intro {
			gap: var(--space-4);
			padding-block: var(--space-2) var(--space-3);
		}

		h1 {
			font-size: var(--font-size-3xl);
		}
	}
</style>

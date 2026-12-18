<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PageProps } from './$types';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import FixturePreviewNotice from '#lib/features/articles/FixturePreviewNotice.svelte';
	import ContributeInvitation from '#lib/features/home/ContributeInvitation.svelte';
	import FeaturedArticles from '#lib/features/home/FeaturedArticles.svelte';
	import RecentChanges from '#lib/features/home/RecentChanges.svelte';
	import SubjectDirectory from '#lib/features/home/SubjectDirectory.svelte';
	import SearchForm from '#lib/features/search/SearchForm.svelte';

	let { data }: PageProps = $props();

	const { articleCount, subjects, featured, recentChanges } = $derived(data.collections);
</script>

<svelte:head>
	<meta
		name="description"
		content="Escarp is an independent, open-source encyclopedia where every documentable subject has a place."
	/>
</svelte:head>

<PageLayout>
	<div class="home">
		{#if data.usingFixtures}
			<FixturePreviewNotice>
				The articles on this page are local sample data. Reading, search and accounts are not
				available yet.
			</FixturePreviewNotice>
		{/if}

		<section class="portal" aria-labelledby="home-heading">
			<h1 id="home-heading" class="wordmark"><Wordmark /></h1>
			<p class="tagline">The open encyclopedia</p>
			<div class="search">
				<SearchForm variant="prominent" />
			</div>
			{#if articleCount > 0}
				<p class="statistics">{articleCount} articles in {subjects.length} subjects</p>
			{/if}
		</section>

		<SubjectDirectory {subjects} />

		<div class="discovery">
			<RecentChanges changes={recentChanges} />
			<FeaturedArticles articles={featured} />
		</div>

		<ContributeInvitation />
	</div>
</PageLayout>

<style>
	.home {
		display: grid;
		gap: var(--space-7);
	}

	.portal {
		display: grid;
		justify-items: center;
		gap: var(--space-3);
		padding-block: var(--space-4) var(--space-2);
		text-align: center;
	}

	.wordmark {
		color: var(--color-text);
		font-size: calc(var(--font-size-4xl) * 1.25);
		line-height: 1;
	}

	.tagline {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
	}

	.search {
		inline-size: 100%;
		max-inline-size: 44rem;
		margin-block-start: var(--space-3);
	}

	.statistics {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.discovery {
		display: grid;
		gap: var(--space-7);
	}

	@media (width >= 48rem) {
		.portal {
			padding-block: var(--space-5) var(--space-4);
		}

		.wordmark {
			font-size: calc(var(--font-size-4xl) * 1.875);
		}
	}

	@media (width >= 64rem) {
		.discovery {
			grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
			gap: var(--space-8);
		}
	}
</style>

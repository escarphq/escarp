<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import {
		arrangePreviews,
		groupFurtherArticles,
		PREVIEW_GRID_COLUMNS
	} from '#lib/features/home/arrangement.ts';
	import ContributeInvitation from '#lib/features/home/ContributeInvitation.svelte';
	import DiscoverArticles from '#lib/features/home/DiscoverArticles.svelte';
	import HomeSection from '#lib/features/home/HomeSection.svelte';
	import LeadArticle from '#lib/features/home/LeadArticle.svelte';
	import MorePreviews from '#lib/features/home/MorePreviews.svelte';
	import RecentChanges from '#lib/features/home/RecentChanges.svelte';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const arrangement = $derived(arrangePreviews(data.previews));
	const hasFurtherPreviews = $derived(
		arrangement.illustrated.length + arrangement.plain.length > 0
	);
	const previewed = $derived(new Set(data.previews.map(({ article }) => article.id)));
	const furtherArticles = $derived(
		groupFurtherArticles(
			data.articles.ok ? data.articles.value.articles : [],
			previewed,
			getLocale()
		)
	);
	const changes = $derived(data.changes.ok ? data.changes.value.changes : []);
	const isEmpty = $derived(
		data.articles.ok && !arrangement.lead && data.changes.ok && changes.length === 0
	);
</script>

<svelte:head>
	<meta name="description" content={m.home_description()} />
</svelte:head>

<PageFrame>
	<div class="home" style:--grid-columns={PREVIEW_GRID_COLUMNS}>
		<header class="welcome">
			<h1>{m.home_tagline()}</h1>
			<p>{m.home_subtitle()}</p>
			<div class="search"><SearchForm variant="prominent" /></div>
		</header>

		{#if arrangement.lead}
			<div class="spotlight">
				<LeadArticle
					title={m.home_lead_recent_title()}
					preview={arrangement.lead}
					moreHref={hasFurtherPreviews ? undefined : resolve('/articles')}
					moreLabel={m.home_recent_all()}
				/>
				<DiscoverArticles groups={furtherArticles} />
			</div>
			{#if hasFurtherPreviews}
				<MorePreviews illustrated={arrangement.illustrated} plain={arrangement.plain} />
			{/if}
		{:else}
			<div class="spotlight">
				<HomeSection
					id="recently-updated"
					title={m.home_lead_recent_title()}
					problem={data.articles.ok ? undefined : m.home_recent_failed()}
				>
					<p class="state">{m.articles_empty()}</p>
				</HomeSection>
				{#if isEmpty}
					<ContributeInvitation />
				{/if}
			</div>
		{/if}

		{#if !isEmpty}
			<div class="activity">
				<RecentChanges {changes} failed={!data.changes.ok} />
				<ContributeInvitation />
			</div>
		{/if}
	</div>
</PageFrame>

<style>
	.home {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7);
		container: home / inline-size;
	}

	.welcome {
		display: grid;
		justify-items: center;
		gap: var(--space-2);
		padding-block: var(--space-5) var(--space-2);
		text-align: center;
	}

	h1 {
		font-size: var(--font-size-3xl);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
	}

	.welcome p {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
	}

	.search {
		--size-control-lg: var(--space-7);

		inline-size: 100%;
		max-inline-size: var(--measure-reading);
		margin-block-start: var(--space-4);
		text-align: start;
	}

	.spotlight,
	.activity {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7) var(--space-6);
		align-items: start;
	}

	@container home (width >= 48rem) {
		.spotlight,
		.activity {
			grid-template-columns: repeat(var(--grid-columns), minmax(0, 1fr));
		}

		.spotlight > :global(:first-child),
		.activity > :global(:first-child) {
			grid-column: span calc(var(--grid-columns) - 1);
		}
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}

		.welcome {
			padding-block-start: var(--space-2);
		}

		.welcome p {
			font-size: var(--font-size-md);
		}
	}
</style>

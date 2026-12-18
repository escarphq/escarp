<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import ContributeInvitation from '#lib/features/home/ContributeInvitation.svelte';
	import HomeSection from '#lib/features/home/HomeSection.svelte';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
</script>

<svelte:head>
	<meta
		name="description"
		content="Escarp is an independent, open-source encyclopedia where every documentable subject has a place."
	/>
</svelte:head>

<PageLayout>
	<div class="home">
		<section class="portal" aria-labelledby="home-heading">
			<h1 id="home-heading" class="wordmark"><Wordmark lockup="home" /></h1>
			<p class="tagline">The open encyclopedia</p>
			<div class="search">
				<SearchForm variant="prominent" />
			</div>
		</section>

		<HomeSection id="articles" title="Articles">
			<p class="empty">
				Article listings are not available yet. Published articles can be opened directly by their
				address.
			</p>
		</HomeSection>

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

	.empty {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
	}

	@media (width >= 48rem) {
		.portal {
			padding-block: var(--space-5) var(--space-4);
		}

		.wordmark {
			font-size: calc(var(--font-size-4xl) * 1.875);
		}
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title="Random article">
	<div class="random">
		<h1>Random article</h1>
		<p>No articles have been published yet, so there is nothing to choose from.</p>
		<p><a href={resolve('/')}>Back to the homepage</a></p>
	</div>
</PageLayout>

<style>
	.random {
		display: grid;
		gap: var(--space-4);
	}

	h1 {
		font-size: var(--font-size-2xl);
	}

	p {
		color: var(--color-text-muted);
	}
</style>

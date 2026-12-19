<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title={m.navigation_random_article()}>
	<div class="random">
		<h1>{m.navigation_random_article()}</h1>
		<p>{m.articles_random_empty()}</p>
		<p><a href={resolve('/')}>{m.articles_random_back()}</a></p>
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

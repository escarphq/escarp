<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageFrame title={m.navigation_random_article()}>
	<div class="random">
		<PageHeading title={m.navigation_random_article()} lead={m.articles_random_empty()} />
		<p><a href={resolve('/')}>{m.articles_random_back()}</a></p>
	</div>
</PageFrame>

<style>
	.random {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
	}
</style>

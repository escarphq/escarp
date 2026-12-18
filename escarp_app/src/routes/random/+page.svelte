<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
</script>

<PageLayout width="reading" title="Random article">
	<div class="random">
		<h1>Random article</h1>
		<Notice title="Random article is not available yet">
			Escarp cannot choose from the published articles yet.
		</Notice>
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
</style>

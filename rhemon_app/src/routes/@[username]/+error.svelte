<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const notFound = $derived(page.status === 404);
	const unavailable = $derived(page.status === 503);
	const heading = $derived.by(() => {
		if (notFound) return m.profile_not_found_title();
		if (unavailable) return m.profile_unavailable_title();
		return m.profile_error_title();
	});
	const message = $derived.by(() => {
		if (notFound) return m.profile_not_found_message();
		if (unavailable) return m.profile_unavailable_message();
		return m.profile_error_message();
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageFrame title={heading}>
	<div class="problem">
		<PageHeading title={heading} lead={message} />
		<p class="links">
			{#if !notFound}
				<RetryButton />
			{/if}
			<a href={resolve('/')}>{m.profile_go_home()}</a>
			<a href={resolve('/search')}>{m.common_search_site()}</a>
		</p>
	</div>
</PageFrame>

<style>
	.problem {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Button from '#lib/components/ui/Button.svelte';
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

<PageLayout width="reading" title={heading}>
	<div class="problem">
		<h1>{heading}</h1>
		<p>{message}</p>
		{#if !notFound}
			<div><Button onclick={() => location.reload()}>{m.profile_retry()}</Button></div>
		{/if}
		<p><a href={resolve('/')}>{m.profile_go_home()}</a></p>
	</div>
</PageLayout>

<style>
	.problem {
		display: grid;
		gap: var(--space-4);
	}

	h1 {
		font-size: var(--font-size-2xl);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}
</style>

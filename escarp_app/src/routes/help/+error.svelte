<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';

	const MESSAGES = HELP_MESSAGES.errors;

	const notFound = $derived(page.status === 404);
	const heading = $derived(notFound ? MESSAGES.notFoundTitle : MESSAGES.unexpectedTitle);
</script>

<HelpPage title={heading} indexable={false}>
	<div class="error">
		<h1>{heading}</h1>
		<p>{notFound ? MESSAGES.notFoundText : MESSAGES.unexpectedText}</p>
		<p class="links">
			<a href={resolve('/help')}>{MESSAGES.goToHelp}</a>
			<a href={resolve('/help/search')}>{HELP_MESSAGES.search.label}</a>
		</p>
	</div>
</HelpPage>

<style>
	.error {
		display: grid;
		gap: var(--space-3);
		max-inline-size: var(--measure-reading);
	}

	h1 {
		font-size: var(--font-size-2xl);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4);
	}
</style>

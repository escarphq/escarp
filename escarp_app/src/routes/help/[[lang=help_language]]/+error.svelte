<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { resolveHelpHomePath, resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import { m } from '#lib/paraglide/messages.js';

	const notFound = $derived(page.status === 404);
	const heading = $derived(notFound ? m.help_not_found_title() : m.error_page_generic_title());
</script>

<HelpPage title={heading} indexable={false}>
	<div class="error">
		<h1>{heading}</h1>
		<p>{notFound ? m.help_not_found_text() : m.error_page_generic_text()}</p>
		<p class="links">
			<a href={resolveHelpHomePath()}>{m.help_go_to()}</a>
			<a href={resolveHelpSearchPath()}>{m.help_search()}</a>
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

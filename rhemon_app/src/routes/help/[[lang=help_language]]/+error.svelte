<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import HelpColumns from '#lib/features/help/HelpColumns.svelte';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { resolveHelpHomePath, resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const notFound = $derived(page.status === 404);
	const heading = $derived(notFound ? m.help_not_found_title() : m.error_page_generic_title());
</script>

{#snippet message()}
	<div class="error">
		<PageHeading
			title={heading}
			lead={notFound ? m.help_not_found_text() : m.error_page_generic_text()}
		/>
		<SearchForm variant="prominent" action={resolveHelpSearchPath()} label={m.help_search()} />
		<p><a href={resolveHelpHomePath()}>{m.help_go_to()}</a></p>
	</div>
{/snippet}

<HelpPage title={heading} indexable={false}>
	<HelpColumns>{@render message()}</HelpColumns>
</HelpPage>

<style>
	.error {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	p {
		font-size: var(--font-size-sm);
	}
</style>

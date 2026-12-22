<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import HelpColumns from '#lib/features/help/HelpColumns.svelte';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import HelpTopicIndex from '#lib/features/help/HelpTopicIndex.svelte';
	import { resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HelpPage description={m.help_description()}>
	<div class="help-home">
		<HelpColumns>
			<PageHeading title={m.help_heading()} lead={m.help_description()} />
			<div class="search">
				<SearchForm variant="prominent" action={resolveHelpSearchPath()} label={m.help_search()} />
			</div>
		</HelpColumns>
		<HelpTopicIndex topics={data.topics} />
	</div>
</HelpPage>

<style>
	.help-home {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7);
	}

	.search {
		max-inline-size: var(--measure-reading);
	}

	@media (width < 48rem) {
		.help-home {
			gap: var(--space-6);
		}
	}
</style>

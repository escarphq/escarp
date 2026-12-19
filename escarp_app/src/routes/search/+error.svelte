<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import { readSearchLocation } from '#lib/features/search/links.ts';
	import SearchPage from '#lib/features/search/SearchPage.svelte';

	const { query, cursor } = $derived(readSearchLocation(page.url));
	const failure = $derived(page.error?.searchFailure ?? 'unavailable');
</script>

<SearchPage {query} isFirstPage={cursor === null} search={{ ok: false, failure }} />

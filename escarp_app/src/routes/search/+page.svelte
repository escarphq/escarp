<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import SearchPage from '#lib/features/search/SearchPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<SearchPage query={data.query} isFirstPage={data.isFirstPage} search={data.search} />

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ComparisonPage from '#lib/features/comparison/ComparisonPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<ComparisonPage
	comparison={data.comparison}
	headRevisionId={data.headRevisionId}
	nextRevisionId={data.nextRevisionId}
	media={data.media}
/>

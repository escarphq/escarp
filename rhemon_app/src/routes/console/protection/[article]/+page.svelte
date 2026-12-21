<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArticleProtectionDetails from '#lib/features/console/protection/ArticleProtectionDetails.svelte';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();
</script>

{#key params.article}
	<ArticleProtectionDetails article={params.article} />
{/key}

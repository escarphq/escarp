<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import HelpDocumentPage from '#lib/features/help/HelpDocumentPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HelpDocumentPage helpDocument={data.helpDocument} topics={data.topics} />

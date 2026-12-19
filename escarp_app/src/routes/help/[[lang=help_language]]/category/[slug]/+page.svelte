<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import HelpTopicPage from '#lib/features/help/HelpTopicPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HelpTopicPage topic={data.topic} topics={data.topics} />

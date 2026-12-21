<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>
		{data.translation ? m.studio_page_title_new_translation() : m.studio_page_title_new_article()}
	</title>
</svelte:head>

{#key data.id}
	<StudioLoader target={{ kind: 'new', id: data.id, translation: data.translation }} />
{/key}

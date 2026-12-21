<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{m.studio_page_title_draft()}</title>
</svelte:head>

{#key data.draftId}
	<StudioLoader target={{ kind: 'draft', draftId: data.draftId }} />
{/key}

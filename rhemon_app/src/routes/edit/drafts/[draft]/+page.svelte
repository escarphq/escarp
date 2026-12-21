<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { SIMPLE_HOST } from '#lib/features/simple-editor/simple-host.ts';
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{m.simple_page_title_draft()}</title>
</svelte:head>

{#key data.draftId}
	<StudioLoader host={SIMPLE_HOST} target={{ kind: 'draft', draftId: data.draftId }} />
{/key}

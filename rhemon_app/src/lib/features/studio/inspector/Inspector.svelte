<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { InspectorTab } from '../session/studio-session.svelte.ts';
	import ContentTab from './ContentTab.svelte';
	import DesignTab from './DesignTab.svelte';
	import DocumentTab from './DocumentTab.svelte';

	interface Props {
		tab: InspectorTab;
	}

	let { tab }: Props = $props();
</script>

<div class="inspector">
	{#if tab === 'design'}
		<DesignTab />
	{:else if tab === 'content'}
		<ContentTab />
	{:else}
		<DocumentTab />
	{/if}
</div>

<style>
	.inspector {
		display: flex;
		flex-direction: column;
		min-inline-size: 0;
		padding-block-end: var(--studio-gap-6);
	}
</style>

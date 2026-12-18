<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CslItem } from '#lib/features/documents/types.ts';
	import { formatCitation } from './citation-style.ts';

	interface Props {
		item: CslItem | undefined;
	}

	let { item }: Props = $props();

	const segments = $derived(formatCitation(item ?? {}));
</script>

{#each segments as segment, index (index)}{#if segment.kind === 'title'}<cite>
			{segment.text}
		</cite>{:else if segment.kind === 'link'}<a href={segment.href} rel="external noopener">
			{segment.text}
		</a>{:else}{segment.text}{/if}{:else}Untitled source{/each}

<style>
	a {
		overflow-wrap: anywhere;
	}
</style>

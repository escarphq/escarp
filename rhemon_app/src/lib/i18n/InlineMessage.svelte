<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		message: (slot: string, secondSlot: string) => string;
		children: Snippet;
		second?: Snippet;
	}

	const SLOT = '\uFFFC';
	const SECOND_SLOT = '\uFFFB';
	const SLOT_PATTERN = new RegExp(`([${SLOT}${SECOND_SLOT}])`);

	let { message, children, second }: Props = $props();

	const parts = $derived(message(SLOT, SECOND_SLOT).split(SLOT_PATTERN));
</script>

{#each parts as part, index (index)}{#if part === SLOT}{@render children()}{:else if part === SECOND_SLOT}{@render second?.()}{:else}{part}{/if}{/each}

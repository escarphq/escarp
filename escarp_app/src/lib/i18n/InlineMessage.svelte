<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		message: (slot: string) => string;
		children: Snippet;
	}

	const SLOT = '\uFFFC';

	let { message, children }: Props = $props();

	const parts = $derived(message(SLOT).split(SLOT));
</script>

{parts[0]}{@render children()}{parts[1]}

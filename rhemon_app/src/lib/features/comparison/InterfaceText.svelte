<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';

	interface Props {
		class?: string;
		children: Snippet;
	}

	let { class: className, children }: Props = $props();
</script>

<span class={className} lang={getLocale()} dir={getTextDirection()}>{@render children()}</span>

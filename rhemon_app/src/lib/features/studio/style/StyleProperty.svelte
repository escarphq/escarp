<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import StyleToggle from './StyleToggle.svelte';

	interface Props {
		title: string;
		present: boolean;
		onadd: () => void;
		onremove: () => void;
		children: Snippet;
	}

	let { title, present, onadd, onremove, children }: Props = $props();
</script>

<div class="property" role="group" aria-label={title}>
	<div class="header">
		<span class="title">{title}</span>
		<StyleToggle {title} {present} {onadd} {onremove} />
	</div>
	{#if present}
		{@render children()}
	{/if}
</div>

<style>
	.property {
		display: grid;
		gap: var(--studio-gap-3);
	}

	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		min-block-size: var(--studio-field-height);
	}

	.title {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}
</style>

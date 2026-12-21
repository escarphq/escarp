<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onDestroy } from 'svelte';
	import ActionButton from '../../../ui/ActionButton.svelte';

	interface Props {
		purpose: string;
		oncancel: () => void;
	}

	let { purpose, oncancel }: Props = $props();

	onDestroy(() => oncancel());
</script>

<div class="banner" role="status">
	<p>{purpose}</p>
	<ActionButton onclick={oncancel}>{m.studio_action_cancel()}</ActionButton>
</div>

<style>
	.banner {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-4);
		border-block-end: 1px solid var(--studio-border);
		background-color: var(--studio-raised);
		color: var(--studio-text);
		line-height: var(--line-height-snug);
	}
</style>

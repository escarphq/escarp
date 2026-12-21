<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ActionButton from '../ui/ActionButton.svelte';

	interface Props {
		onunify: () => void;
	}

	let { onunify }: Props = $props();
</script>

<p>{m.studio_style_mixed()}</p>
<ActionButton onclick={onunify}>{m.studio_style_unify()}</ActionButton>

<style>
	p {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

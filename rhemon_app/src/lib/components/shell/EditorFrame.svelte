<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/encyclopedia.css';
	import type { Snippet } from 'svelte';
	import RestrictionNotice from '#lib/features/restrictions/RestrictionNotice.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();
</script>

<div class="editor-frame" data-area="encyclopedia">
	<a class="skip-link visually-hidden" href="#main-content">{m.shell_skip_to_content()}</a>
	<RestrictionNotice />
	{@render children()}
</div>

<style>
	.editor-frame {
		min-block-size: 100dvh;
	}

	.skip-link {
		position: fixed;
		inset-block-start: var(--space-2);
		inset-inline-start: var(--space-2);
		z-index: var(--layer-overlay);
		padding: var(--space-2) var(--space-4);
		background-color: var(--color-text);
		color: var(--color-background);
		text-decoration: none;
	}
</style>

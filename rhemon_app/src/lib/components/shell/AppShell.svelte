<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import RestrictionNotice from '#lib/features/restrictions/RestrictionNotice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import SiteFooter from './SiteFooter.svelte';
	import SiteHeader from './SiteHeader.svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();
</script>

<a class="skip-link visually-hidden" href="#main-content">{m.shell_skip_to_content()}</a>

<div class="shell">
	<SiteHeader />
	<RestrictionNotice />
	<main id="main-content" tabindex="-1">
		{@render children()}
	</main>
	<SiteFooter />
</div>

<style>
	.skip-link {
		position: fixed;
		inset-block-start: var(--space-2);
		inset-inline-start: var(--space-2);
		z-index: var(--layer-overlay);
		padding: var(--space-2) var(--space-4);
		border-radius: var(--radius-md);
		background-color: var(--color-action);
		color: var(--color-on-action);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.shell {
		display: flex;
		flex-direction: column;
		min-block-size: 100dvh;
	}

	main {
		flex: 1;
	}

	main:focus {
		outline: none;
	}
</style>

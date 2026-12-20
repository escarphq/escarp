<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { MediaQuery } from 'svelte/reactivity';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const roomy = new MediaQuery('min-width: 64rem');
	const titleId = $props.id();

	let started = $state(roomy.current);
	let heading = $state<HTMLElement>();

	$effect(() => {
		if (roomy.current) {
			started = true;
			return;
		}
		void focusElement(() => heading);
	});
</script>

{#if started}
	<div class="workspace" inert={!roomy.current}>
		{@render children()}
	</div>
{/if}
{#if !roomy.current}
	<main class="screen-notice" aria-labelledby={titleId}>
		<div class="content">
			<h1 id={titleId} bind:this={heading} tabindex="-1">{m.screen_size_title()}</h1>
			<p>{m.screen_size_text()}</p>
			{#if started}
				<p>{m.screen_size_kept()}</p>
			{/if}
			<a href={resolve('/')}>{m.screen_size_home()}</a>
		</div>
	</main>
{/if}

<style>
	.workspace {
		display: contents;
	}

	.screen-notice {
		position: fixed;
		inset: 0;
		z-index: var(--layer-overlay);
		display: grid;
		place-items: center;
		overflow-y: auto;
		padding: var(--space-4);
		background-color: var(--color-surface);
		color: var(--color-text);
	}

	.content {
		display: grid;
		gap: var(--space-3);
		max-inline-size: var(--size-dialog);
	}

	h1 {
		margin: 0;
		font-size: var(--font-size-xl);
	}

	h1:focus {
		outline: none;
	}

	p {
		margin: 0;
		color: var(--color-text-muted);
	}

	a {
		justify-self: start;
		color: var(--color-accent);
	}
</style>

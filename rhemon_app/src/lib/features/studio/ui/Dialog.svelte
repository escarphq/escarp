<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';
	import IconButton from './IconButton.svelte';

	interface Props {
		title: string;
		element?: HTMLDialogElement;
		width?: string;
		locked?: boolean;
		children: Snippet;
		actions?: Snippet;
		onclose: () => void;
	}

	let {
		title,
		element = $bindable(),
		width = '28rem',
		locked = false,
		children,
		actions,
		onclose
	}: Props = $props();

	const titleId = $props.id();

	$effect(() => {
		element?.showModal();
	});
</script>

<dialog
	bind:this={element}
	class="dialog"
	style:--dialog-width={width}
	aria-labelledby={titleId}
	{onclose}
	oncancel={(event) => {
		if (locked) event.preventDefault();
	}}
	onclick={(event) => {
		if (event.target === element && !locked) element?.close();
	}}
>
	<header class="header">
		<h2 id={titleId}>{title}</h2>
		{#if !locked}
			<IconButton
				icon={X}
				label={m.studio_action_close()}
				size="sm"
				onclick={() => element?.close()}
			/>
		{/if}
	</header>
	<div class="body">
		{@render children()}
		{#if actions}
			<div class="actions">{@render actions()}</div>
		{/if}
	</div>
</dialog>

<style>
	.dialog {
		inline-size: min(var(--dialog-width), calc(100vw - 2rem));
		max-block-size: calc(100vh - 4rem);
		margin: auto;
		padding: 0;
		border: 0;
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		color: var(--studio-text);
		box-shadow: var(--studio-shadow-menu);
		font-size: var(--studio-font-size);
	}

	.dialog::backdrop {
		background-color: oklch(0% 0 0 / 0.4);
	}

	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		min-block-size: var(--studio-panel-header-height);
		padding: var(--studio-gap-3) var(--studio-gap-4) var(--studio-gap-3) var(--studio-gap-6);
		border-block-end: 1px solid var(--studio-border);
	}

	h2 {
		font-size: var(--studio-font-size-title);
	}

	.body {
		display: grid;
		gap: var(--studio-gap-5);
		padding: var(--studio-gap-6);
		line-height: var(--line-height-snug);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--studio-gap-3);
		margin-block-start: var(--studio-gap-3);
	}
</style>

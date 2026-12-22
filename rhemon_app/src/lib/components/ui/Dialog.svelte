<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, type Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		busy?: boolean;
		children: Snippet<[close: () => void]>;
		onclose: () => void;
	}

	let { title, description, busy = false, children, onclose }: Props = $props();

	const titleId = $props.id();
	const descriptionId = `${titleId}-description`;

	let dialog = $state<HTMLDialogElement>();

	onMount(() => dialog?.showModal());

	function close() {
		if (!busy) dialog?.close();
	}

	function handleClose() {
		if (busy) dialog?.showModal();
		else onclose();
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby={titleId}
	aria-describedby={description ? descriptionId : undefined}
	aria-busy={busy}
	onclose={handleClose}
	oncancel={(event) => {
		if (busy) event.preventDefault();
	}}
>
	<div class="content">
		<h2 id={titleId}>{title}</h2>
		{#if description}
			<p id={descriptionId}>{description}</p>
		{/if}
		{@render children(close)}
	</div>
</dialog>

<style>
	dialog {
		inline-size: min(var(--size-dialog), 100vw - var(--space-6));
		max-inline-size: none;
		max-block-size: calc(100dvh - var(--space-6));
		margin: auto;
		padding: 0;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-lg);
		background-color: var(--color-surface);
		color: var(--color-text);
		font-size: var(--dialog-font-size, inherit);
		box-shadow: var(--shadow-md);
		overflow-y: auto;
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	.content {
		display: grid;
		gap: var(--space-4);
		padding: var(--space-5);
	}

	h2 {
		font-size: var(--font-size-xl);
		overflow-wrap: anywhere;
	}

	p {
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}
</style>

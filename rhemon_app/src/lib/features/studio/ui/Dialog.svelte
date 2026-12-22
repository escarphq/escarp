<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { keepAboveKeyboard } from './dialog-viewport.ts';
	import IconButton from './IconButton.svelte';

	interface Props {
		title: string;
		element?: HTMLDialogElement;
		width?: string;
		locked?: boolean;
		fixedActions?: boolean;
		children: Snippet;
		actions?: Snippet;
		onclose: () => void;
	}

	let {
		title,
		element = $bindable(),
		width = '28rem',
		locked = false,
		fixedActions = false,
		children,
		actions,
		onclose
	}: Props = $props();

	const SCROLL_TOLERANCE = 1;

	const titleId = $props.id();

	let scrollable = $state(false);
	let atEnd = $state(true);

	const followScrolling: Attachment<HTMLElement> = (region) => {
		function measure() {
			const { scrollHeight, clientHeight, scrollTop } = region;
			scrollable = scrollHeight - clientHeight > SCROLL_TOLERANCE;
			atEnd = scrollHeight - clientHeight - scrollTop <= SCROLL_TOLERANCE;
		}
		const observer = new ResizeObserver(measure);
		observer.observe(region);
		for (const child of region.children) observer.observe(child);
		region.addEventListener('scroll', measure, { passive: true });
		return () => {
			observer.disconnect();
			region.removeEventListener('scroll', measure);
		};
	};

	$effect(() => {
		element?.showModal();
	});
</script>

<dialog
	bind:this={element}
	class={['dialog', { 'fixed-actions': fixedActions }]}
	{@attach fixedActions ? keepAboveKeyboard : undefined}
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
	{#if fixedActions}
		<div class="scroll-region" data-scroll-region {@attach followScrolling}>
			<div class="body">{@render children()}</div>
		</div>
		{#if actions}
			<footer class="footer">
				{#if scrollable}
					<p class={['more', { reached: atEnd }]} aria-hidden="true">
						<ArrowDown class="studio-icon" />
						<span>{m.studio_dialog_more_below()}</span>
					</p>
				{/if}
				<div class="actions">{@render actions()}</div>
			</footer>
		{/if}
	{:else}
		<div class="body">
			{@render children()}
			{#if actions}
				<div class="actions">{@render actions()}</div>
			{/if}
		</div>
	{/if}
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
		font-size: var(--studio-dialog-title-size, var(--studio-font-size-title));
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

	.fixed-actions {
		--visible-height: var(--dialog-visible-height, 100dvh);
		--visible-offset: var(--dialog-visible-offset, 0px);

		inset-block: var(--visible-offset)
			max(0px, calc(100% - var(--visible-offset) - var(--visible-height)));
		container: studio-dialog / inline-size;
		inline-size: min(var(--dialog-width), 100vw - min(2rem, 10vw));
		max-inline-size: none;
		max-block-size: calc(var(--visible-height) - 2 * clamp(0.5rem, 4dvh, 2rem));
		overflow-y: auto;
	}

	.fixed-actions[open] {
		display: flex;
		flex-direction: column;
	}

	.fixed-actions > .header,
	.footer {
		flex: none;
	}

	.fixed-actions h2 {
		min-inline-size: 0;
		overflow-wrap: anywhere;
		hyphens: auto;
	}

	.scroll-region .body {
		grid-template-columns: minmax(0, 1fr);
		overflow-wrap: break-word;
	}

	.scroll-region {
		position: relative;
		flex: 0 1 auto;
		min-block-size: 5rem;
		overflow-y: auto;
		overscroll-behavior: contain;
	}

	.footer {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--studio-gap-2) var(--studio-gap-4);
		padding: var(--studio-gap-4) var(--studio-gap-6);
		border-block-start: 1px solid var(--studio-border);
	}

	.footer .actions {
		margin-block-start: 0;
	}

	.more {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		margin-inline-end: auto;
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.more :global(.studio-icon) {
		inline-size: 1em;
		block-size: 1em;
	}

	.more.reached {
		visibility: hidden;
	}

	@container studio-dialog (width < 22rem) {
		.footer {
			--studio-gap-6: var(--studio-gap-5);
		}

		.footer .actions {
			--studio-gap-5: var(--studio-gap-4);
		}
	}

	@container studio-dialog (width < 12rem) {
		.header {
			min-block-size: 0;
			padding: var(--studio-gap-2);
		}

		h2 {
			font-size: var(--studio-font-size);
		}

		.scroll-region .body {
			padding: var(--studio-gap-4);
		}

		.footer {
			position: relative;
			padding: var(--studio-gap-3) var(--studio-gap-4);
		}

		.footer .actions {
			--studio-gap-5: var(--studio-gap-3);

			gap: var(--studio-gap-2);
		}

		.more {
			position: absolute;
			inset-block-end: 100%;
			inset-inline-end: 0;
			padding: var(--studio-gap-2);
			background-color: var(--studio-panel);
			pointer-events: none;
		}

		.more span {
			display: none;
		}
	}
</style>

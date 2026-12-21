<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { StudioIcon } from '../ui/icon.ts';
	import type { Diagnostic } from './diagnostics.ts';
	import { SEVERITY_ICONS, SEVERITY_LABELS } from './severity.ts';

	interface Props {
		id: string;
		diagnostics: readonly Diagnostic[];
		summary: string;
		right: number;
		bottom: number;
		describe: (diagnostic: Diagnostic) => string;
		onselect: (diagnostic: Diagnostic) => void;
		onclose: (returnFocus: boolean) => void;
	}

	const ITEM_SELECTOR = '[data-check-item]';

	let { id, diagnostics, summary, right, bottom, describe, onselect, onclose }: Props = $props();

	let element: HTMLDivElement | undefined = $state();

	function listItems(): HTMLElement[] {
		return element ? [...element.querySelectorAll<HTMLElement>(ITEM_SELECTOR)] : [];
	}

	function focusItem(index: number) {
		const items = listItems();
		if (items.length === 0) return;
		items[(index + items.length) % items.length].focus();
	}

	function currentIndex(): number {
		return listItems().findIndex((item) => item === document.activeElement);
	}

	function handleKeydown(event: KeyboardEvent) {
		const handlers: Record<string, () => void> = {
			ArrowDown: () => focusItem(currentIndex() + 1),
			ArrowUp: () => focusItem(currentIndex() < 0 ? -1 : currentIndex() - 1),
			Home: () => focusItem(0),
			End: () => focusItem(-1),
			Escape: () => onclose(true)
		};
		const handler = handlers[event.key];
		if (!handler) return;
		event.preventDefault();
		event.stopPropagation();
		handler();
	}

	function handleFocusOut(event: FocusEvent) {
		const next = event.relatedTarget;
		if (next instanceof Node && element?.contains(next)) return;
		if (next instanceof Element && next.closest('[data-checks-root]')) return;
		if (next !== null) onclose(false);
	}

	$effect(() => {
		if (!element) return;
		if (listItems().length > 0) focusItem(0);
		else element.focus();
	});
</script>

<div
	bind:this={element}
	{id}
	class="popover"
	role="dialog"
	aria-label={m.studio_checks_trigger()}
	tabindex="-1"
	data-checks-root
	style:right="{right}px"
	style:bottom="{bottom}px"
	onkeydown={handleKeydown}
	onfocusout={handleFocusOut}
>
	<header class="header">
		<span class="title">{m.studio_field_checks()}</span>
		<span class="summary">{summary}</span>
	</header>
	{#if diagnostics.length === 0}
		<p class="empty">{m.studio_checks_none()}</p>
	{:else}
		<ul class="list">
			{#each diagnostics as diagnostic (diagnostic.id)}
				{@const Icon = SEVERITY_ICONS[diagnostic.severity]}
				<li>
					{#if diagnostic.nodeId !== undefined}
						<button type="button" class="item" data-check-item onclick={() => onselect(diagnostic)}>
							{@render body(diagnostic, Icon)}
						</button>
					{:else}
						<div class="item static">
							{@render body(diagnostic, Icon)}
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>

{#snippet body(diagnostic: Diagnostic, Icon: StudioIcon)}
	<Icon class={['studio-icon', 'severity', diagnostic.severity]} aria-hidden="true" />
	<span class="text">
		<span class="message">
			<span class="visually-hidden">{SEVERITY_LABELS[diagnostic.severity]}:</span>
			{diagnostic.message}
		</span>
		<span class="context">{describe(diagnostic)}</span>
	</span>
{/snippet}

<style>
	.popover {
		position: fixed;
		z-index: var(--studio-layer-menu);
		display: flex;
		flex-direction: column;
		inline-size: 20rem;
		max-block-size: min(24rem, calc(100vh - 6rem));
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-raised);
		box-shadow: var(--studio-shadow-menu);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		white-space: normal;
		outline: none;
	}

	.header {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-block-end: 1px solid var(--studio-border-strong);
	}

	.title {
		font-weight: var(--font-weight-semibold);
	}

	.summary {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.empty {
		margin: 0;
		padding: var(--studio-gap-5);
		color: var(--studio-text-muted);
	}

	.list {
		margin: 0;
		padding: var(--studio-gap-2);
		overflow-y: auto;
		list-style: none;
	}

	.item {
		display: grid;
		grid-template-columns: var(--studio-icon-size) minmax(0, 1fr);
		align-items: start;
		gap: var(--studio-gap-4);
		inline-size: 100%;
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		text-align: start;
		outline: none;
	}

	button.item:hover,
	button.item:focus-visible {
		background-color: var(--studio-hover);
	}

	.text {
		display: flex;
		flex-direction: column;
		gap: var(--studio-gap-1);
		min-inline-size: 0;
	}

	.context {
		overflow: hidden;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.item :global(.severity) {
		margin-block-start: 0.0625rem;
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.item :global(.severity.error) {
		color: var(--studio-danger);
	}

	.item :global(.severity.warning) {
		color: var(--studio-warning);
	}

	.item :global(.severity.info) {
		color: var(--studio-info);
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import { Menu } from '#lib/components/ui/menu.svelte.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ContentsLink } from './contents-links.ts';

	interface Props {
		entries: readonly ContentsLink[];
	}

	let { entries }: Props = $props();

	const panelId = $props.id();
	const disclosure = new Menu();

	function closeOnEscape(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !disclosure.open) return;
		event.preventDefault();
		disclosure.close({ restoreFocus: true });
	}

	function closeWhenLeft(event: FocusEvent) {
		if (!(event.relatedTarget instanceof Node)) return;
		if (disclosure.container?.contains(event.relatedTarget)) return;
		disclosure.close({ restoreFocus: false });
	}
</script>

<div class="contents-disclosure" bind:this={disclosure.container} onfocusout={closeWhenLeft}>
	<button
		bind:this={disclosure.trigger}
		type="button"
		class="trigger"
		aria-expanded={disclosure.open}
		aria-controls={panelId}
		onclick={() => (disclosure.open = !disclosure.open)}
		onkeydown={closeOnEscape}
	>
		{m.reader_contents()}
		<ChevronDown class="icon" aria-hidden="true" />
	</button>
	<nav id={panelId} class="panel" aria-label={m.reader_contents()} hidden={!disclosure.open}>
		<ol>
			{#each entries as entry (entry.id)}
				<li>
					<a
						href="#{entry.id}"
						lang={entry.language}
						dir={getContentDirection(entry.language)}
						onclick={() => disclosure.close({ restoreFocus: false })}
						onkeydown={closeOnEscape}
					>
						{entry.title}
					</a>
				</li>
			{/each}
		</ol>
	</nav>
</div>

<style>
	.contents-disclosure {
		position: relative;
	}

	.trigger {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control-sm);
		padding-inline: var(--tool-padding, var(--space-3));
		border: var(--border-width-thin) solid var(--tool-border, var(--color-control-border));
		border-radius: var(--radius-md);
		background-color: var(--tool-background, var(--color-surface));
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--tool-weight, var(--font-weight-medium));
		cursor: pointer;
	}

	.trigger:hover,
	.trigger[aria-expanded='true'] {
		background-color: var(--color-surface-muted);
	}

	.trigger :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
		transition: rotate var(--duration-fast) var(--easing-standard);
	}

	.trigger[aria-expanded='true'] :global(.icon) {
		rotate: 180deg;
	}

	.panel {
		position: absolute;
		inset-block-start: calc(100% + var(--space-1));
		inset-inline-end: 0;
		z-index: var(--layer-overlay);
		inline-size: max-content;
		max-inline-size: min(var(--size-drawer), 100vw - 2 * var(--space-4));
		max-block-size: 70dvh;
		padding: var(--space-2);
		overflow-y: auto;
		overscroll-behavior: contain;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
	}

	.panel[hidden] {
		display: none;
	}

	ol {
		padding: 0;
		list-style: none;
	}

	a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-2);
		border-radius: var(--radius-sm);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
		text-decoration: none;
	}

	a:hover {
		background-color: var(--color-surface-muted);
		text-decoration: underline;
	}

	a:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	@media (width < 48rem) {
		.contents-disclosure {
			position: static;
		}

		.panel {
			inset-inline: 0 auto;
		}
	}
</style>

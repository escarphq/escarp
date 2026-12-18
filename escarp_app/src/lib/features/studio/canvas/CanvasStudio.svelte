<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { ArrowLeft, Info } from '@lucide/svelte';
	import { untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import type { ArticleDocument } from '#lib/features/documents/types.ts';
	import type { MediaResolver } from '#lib/features/reader/media.ts';
	import { CommandRegistry, isApplePlatform } from '../core/commands.ts';
	import { CanvasEditor } from './canvas-editor.svelte.ts';
	import CanvasInspector from './CanvasInspector.svelte';
	import CanvasSidebar from './CanvasSidebar.svelte';
	import CanvasToolbar from './CanvasToolbar.svelte';
	import CanvasViewport from './CanvasViewport.svelte';
	import { createCanvasCommands } from './commands.ts';
	import { CanvasInteraction } from './interaction.svelte.ts';
	import LayoutHint from './LayoutHint.svelte';

	interface Props {
		slug: string;
		title: string;
		document: ArticleDocument;
		resolveMedia: MediaResolver;
	}

	let { slug, title, document, resolveMedia }: Props = $props();

	const editor = new CanvasEditor(untrack(() => document));
	const interaction = new CanvasInteraction(editor);
	const commands = new CommandRegistry(createCanvasCommands(editor), isApplePlatform());

	function isTextEntry(target: EventTarget | null): boolean {
		return (
			target instanceof HTMLElement &&
			(target.isContentEditable || target.matches('input, textarea, select'))
		);
	}

	function isActivatable(target: EventTarget | null): boolean {
		return (
			target instanceof HTMLElement &&
			target.closest('button, a, input, select, textarea, [role="option"], [role="treeitem"]') !==
				null
		);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.code === 'Space' && !isActivatable(event.target)) {
			event.preventDefault();
			interaction.spacePressed = true;
			return;
		}
		if (isTextEntry(event.target)) return;
		if (event.key === 'Escape' && interaction.cancel()) {
			event.preventDefault();
			return;
		}
		const command = commands.findByKeystroke(event);
		if (!command) return;
		event.preventDefault();
		if (command.isAvailable()) command.run();
	}

	function handleKeyup(event: KeyboardEvent) {
		if (event.code === 'Space') interaction.spacePressed = false;
	}
</script>

<svelte:window
	onkeydown={handleKeydown}
	onkeyup={handleKeyup}
	onblur={() => (interaction.spacePressed = false)}
/>

<div class="studio">
	<header class="header">
		<a class="back" href={resolve('/articles/[slug]', { slug })}>
			<ArrowLeft class="icon" aria-hidden="true" />
			<span>Back to article</span>
		</a>
		<h1 class="title">
			<span class="product">Studio</span>
			<span>{title}</span>
		</h1>
		<p class="unsaved" role="note">
			<Info class="icon" aria-hidden="true" />
			Prototype: changes stay in this tab and are not saved.
		</p>
	</header>
	<CanvasToolbar {editor} {commands} />
	<main class="workspace">
		<CanvasSidebar {editor} />
		<div class="canvas-area">
			<LayoutHint {editor} />
			<CanvasViewport {editor} {interaction} {resolveMedia} />
		</div>
		<CanvasInspector {editor} />
	</main>
</div>

<style>
	.studio {
		--studio-dash: 4 4;
		--studio-disabled-opacity: 0.45;
		--studio-zoom-label-size: 3.5rem;
		--studio-sidebar-size: 16rem;
		--studio-inspector-size: 16rem;
		--studio-label-tracking: 0.06em;

		display: grid;
		grid-template-rows: auto auto minmax(0, 1fr);
		block-size: 100dvh;
		background-color: var(--color-background);
	}

	.header {
		display: flex;
		align-items: center;
		gap: var(--space-4);
		padding: var(--space-2) var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
	}

	.back {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		text-decoration: none;
	}

	.back:hover {
		color: var(--color-text);
	}

	.title {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		font-size: var(--font-size-md);
	}

	.product {
		color: var(--color-brand-text);
	}

	.unsaved {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		margin-inline-start: auto;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.header :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.unsaved :global(.icon) {
		color: var(--color-warning);
	}

	.workspace {
		display: grid;
		grid-template-columns: var(--studio-sidebar-size) minmax(0, 1fr) var(--studio-inspector-size);
		min-block-size: 0;
	}

	.canvas-area {
		position: relative;
		display: flex;
		flex-direction: column;
		min-block-size: 0;
	}
</style>

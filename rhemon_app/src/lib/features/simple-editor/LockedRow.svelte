<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Lock from '@lucide/svelte/icons/lock';
	import { STUDIO_ROUTES } from '#lib/features/studio/editor-routes.ts';
	import { resolveElement, resolveElementIcon } from '#lib/features/studio/elements/registry.ts';
	import { switchEditor } from '#lib/features/studio/shell/switch-editor.ts';
	import { m } from '#lib/paraglide/messages.js';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { LockedRow } from './outline.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		row: LockedRow;
	}

	const MAX_LISTED = 5;

	let { row }: Props = $props();

	const { session } = getSimpleEditor();

	const elements = $derived(
		row.ids.slice(0, MAX_LISTED).map((id) => {
			const node = session.document.nodes[id];
			const { label, describe } = resolveElement(node);
			return { id, label, detail: describe(node), icon: resolveElementIcon(node) };
		})
	);
	const more = $derived(row.ids.length - elements.length);
</script>

<EditorRowFrame {row}>
	<div class="locked" role="group" aria-label={m.simple_locked_label()}>
		<ul>
			{#each elements as element (element.id)}
				<li>
					<element.icon class="studio-icon" aria-hidden="true" />
					<span>
						<strong>{element.label}</strong>
						{#if element.detail && element.detail !== element.label}
							· {element.detail}
						{/if}
					</span>
				</li>
			{/each}
			{#if more > 0}<li>{m.simple_locked_more({ count: more })}</li>{/if}
		</ul>
		<p>
			<Lock class="studio-icon" aria-hidden="true" />
			<span>
				{m.simple_locked_note()}
				<button type="button" onclick={() => void switchEditor(session, STUDIO_ROUTES)}>
					{m.simple_open_in_studio()}
				</button>
			</span>
		</p>
	</div>
</EditorRowFrame>

<style>
	.locked {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) dashed var(--color-control-border);
		border-radius: var(--radius-md);
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	ul {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li,
	p {
		display: flex;
		gap: var(--space-2);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
	}

	button {
		color: var(--color-accent);
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PencilOff from '@lucide/svelte/icons/pencil-off';
	import { STUDIO_ROUTES } from '#lib/features/studio/editor-routes.ts';
	import { resolveElement, resolveElementIcon } from '#lib/features/studio/elements/registry.ts';
	import { switchEditor } from '#lib/features/studio/shell/switch-editor.ts';
	import { m } from '#lib/paraglide/messages.js';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { UneditableRow } from './outline.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		row: UneditableRow;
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
	<div class="simple-element uneditable" role="group" aria-label={m.simple_uneditable_label()}>
		<div class="simple-element-title">
			<PencilOff class="studio-icon" aria-hidden="true" />
			<span>{m.simple_uneditable_label()}</span>
			<span>{m.simple_uneditable_note()}</span>
			<button
				type="button"
				class="simple-action"
				onclick={() => void switchEditor(session, STUDIO_ROUTES)}
			>
				{m.simple_open_in_studio()}
			</button>
		</div>
		<ul>
			{#each elements as element (element.id)}
				<li>
					<element.icon class="studio-icon" aria-hidden="true" />
					<span>
						{element.label}
						{#if element.detail && element.detail !== element.label}
							<span class="detail">{element.detail}</span>
						{/if}
					</span>
				</li>
			{/each}
			{#if more > 0}<li class="detail">{m.simple_uneditable_more({ count: more })}</li>{/if}
		</ul>
	</div>
</EditorRowFrame>

<style>
	.uneditable {
		gap: 0;
		padding-block: var(--space-1) var(--space-2);
	}

	ul {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-4);
		margin: 0;
		padding: 0;
		padding-inline-start: calc(var(--size-icon) + var(--space-2));
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-inline-size: 0;
	}

	li :global(.studio-icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.detail {
		color: var(--color-text-muted);
	}
</style>

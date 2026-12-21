<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { isShapeKind, SHAPE_KINDS } from '#lib/features/documents/shapes.ts';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { describeShape } from '../elements/shape-kinds.ts';
	import ShapeGlyph from '../elements/ShapeGlyph.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { moveRadioFocus } from '../style/radio-keys.ts';
	import { shareValue } from '../style/style-edit.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import { tooltip } from '../ui/tooltip.ts';
	import { changeShapeKinds } from './inspector-actions.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const { editor } = getStudioSession();

	const shared = $derived(shareValue(ids.map((id) => editor.document.nodes[id].shape)).value);
	const shape = $derived(isShapeKind(shared) ? shared : undefined);
	const focusable = $derived(shape ?? SHAPE_KINDS[0]);
</script>

<PanelSection title={m.studio_shape_title()}>
	<div
		class="shapes"
		role="radiogroup"
		aria-label={m.studio_shape_title()}
		tabindex="-1"
		onkeydown={moveRadioFocus}
	>
		{#each SHAPE_KINDS as kind (kind)}
			<button
				type="button"
				role="radio"
				class="shape"
				aria-label={describeShape(kind)}
				aria-checked={kind === shape}
				tabindex={kind === focusable ? 0 : -1}
				{@attach tooltip({ label: describeShape(kind) })}
				onclick={() => changeShapeKinds(editor, ids, kind)}
			>
				<ShapeGlyph shape={kind} />
			</button>
		{/each}
	</div>
</PanelSection>

<style>
	.shapes {
		display: grid;
		grid-template-columns: repeat(8, minmax(0, 1fr));
		gap: var(--studio-gap-1);
	}

	.shape {
		display: grid;
		place-items: center;
		aspect-ratio: 1;
		border-radius: var(--studio-radius);
		color: var(--studio-text-subtle);
	}

	.shape:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.shape[aria-checked='true'] {
		background-color: var(--studio-pressed);
		color: var(--studio-accent-text);
	}
</style>

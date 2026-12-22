<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Link from '@lucide/svelte/icons/link';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import type { Frame, NodeId } from '#lib/features/documents/types.ts';
	import { canPerform } from '../elements/registry.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import { MIN_FRAME_SIZE, readSharedValue, type FrameField } from './frame-fields.ts';
	import { updateSelectedFrames } from './inspector-actions.ts';
	import { describeFrameLock } from './layout-notes.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	let keepProportions = $state(false);

	const frames = $derived(
		ids.map((id) => editor.frameOf(id)).filter((frame): frame is Frame => frame !== undefined)
	);
	const movable = $derived(
		ids.some((id) => {
			const node = editor.document.nodes[id];
			return node !== undefined && canPerform(node, 'canvas', 'move');
		})
	);
	const reason = $derived(
		editor.describeSelectionLock() ??
			describeFrameLock(editor.layoutMode, editor.breakpoint, movable)
	);
	const disabled = $derived(reason !== undefined || frames.length === 0);

	function field(name: FrameField) {
		return readSharedValue(frames, name);
	}

	function commit(name: FrameField) {
		return (value: number) => updateSelectedFrames(editor, name, value, keepProportions);
	}
</script>

<PanelSection title={m.studio_transform_title()}>
	<div class="grid">
		<NumberField
			label={m.studio_transform_x()}
			prefix="X"
			{...field('x')}
			{disabled}
			{reason}
			placeholder="–"
			oncommit={commit('x')}
		/>
		<NumberField
			label={m.studio_transform_y()}
			prefix="Y"
			{...field('y')}
			{disabled}
			{reason}
			placeholder="–"
			oncommit={commit('y')}
		/>
		<span aria-hidden="true"></span>
		<NumberField
			label={m.studio_transform_width()}
			prefix="W"
			{...field('width')}
			min={MIN_FRAME_SIZE}
			{disabled}
			{reason}
			placeholder="–"
			oncommit={commit('width')}
		/>
		<NumberField
			label={m.studio_transform_height()}
			prefix="H"
			{...field('height')}
			min={MIN_FRAME_SIZE}
			{disabled}
			{reason}
			placeholder="–"
			oncommit={commit('height')}
		/>
		<IconButton
			icon={Link}
			label={m.studio_transform_constrain()}
			size="sm"
			pressed={keepProportions}
			{disabled}
			{reason}
			onclick={() => (keepProportions = !keepProportions)}
		/>
		<NumberField
			label={m.studio_transform_rotation()}
			icon={RotateCw}
			{...field('rotation')}
			unit="°"
			{disabled}
			{reason}
			placeholder="–"
			oncommit={commit('rotation')}
		/>
	</div>
	{#if reason}
		<p class="reason">{reason}</p>
	{/if}
</PanelSection>

<style>
	.grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		align-items: center;
		gap: var(--studio-gap-3);
	}

	.grid > :global(.icon-button) {
		justify-self: center;
	}

	.grid > :global(.icon-button[aria-pressed='true']) {
		color: var(--studio-accent-text);
	}

	.reason {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

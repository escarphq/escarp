<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import AlignCenterHorizontal from '@lucide/svelte/icons/align-center-horizontal';
	import AlignCenterVertical from '@lucide/svelte/icons/align-center-vertical';
	import AlignEndHorizontal from '@lucide/svelte/icons/align-end-horizontal';
	import AlignEndVertical from '@lucide/svelte/icons/align-end-vertical';
	import AlignHorizontalDistributeCenter from '@lucide/svelte/icons/align-horizontal-distribute-center';
	import AlignStartHorizontal from '@lucide/svelte/icons/align-start-horizontal';
	import AlignStartVertical from '@lucide/svelte/icons/align-start-vertical';
	import AlignVerticalDistributeCenter from '@lucide/svelte/icons/align-vertical-distribute-center';
	import { collectMovableFrames } from '../canvas/actions.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import type { StudioIcon } from '../ui/icon.ts';
	import IconButton from '../ui/IconButton.svelte';
	import { MIN_DISTRIBUTED_COUNT, type Alignment, type DistributionAxis } from './alignment.ts';
	import {
		ALIGNMENT_LABELS,
		alignSelection,
		DISTRIBUTION_LABELS,
		distributeSelection
	} from './inspector-actions.ts';
	import { describeFrameLock } from './layout-notes.ts';

	const session = getStudioSession();
	const { editor } = session;

	const ALIGNMENTS: readonly { alignment: Alignment; icon: StudioIcon }[] = [
		{ alignment: 'left', icon: AlignStartVertical },
		{ alignment: 'center', icon: AlignCenterVertical },
		{ alignment: 'right', icon: AlignEndVertical },
		{ alignment: 'top', icon: AlignStartHorizontal },
		{ alignment: 'middle', icon: AlignCenterHorizontal },
		{ alignment: 'bottom', icon: AlignEndHorizontal }
	];

	const DISTRIBUTIONS: readonly { axis: DistributionAxis; icon: StudioIcon }[] = [
		{ axis: 'horizontal', icon: AlignHorizontalDistributeCenter },
		{ axis: 'vertical', icon: AlignVerticalDistributeCenter }
	];

	const DISTRIBUTION_REASON = m.studio_align_distribute_reason({ count: MIN_DISTRIBUTED_COUNT });

	const movableCount = $derived(collectMovableFrames(editor).size);
	const lockReason = $derived(
		editor.describeSelectionLock() ??
			describeFrameLock(editor.layoutMode, editor.breakpoint, movableCount > 0)
	);
	const toCanvas = $derived(movableCount === 1);
</script>

<div class="alignment-bar" role="toolbar" aria-label={m.studio_align_toolbar()}>
	{#each ALIGNMENTS as { alignment, icon } (alignment)}
		<IconButton
			{icon}
			label={toCanvas
				? m.studio_align_to_canvas({ label: ALIGNMENT_LABELS[alignment] })
				: ALIGNMENT_LABELS[alignment]}
			disabled={lockReason !== undefined}
			reason={lockReason}
			onclick={() => alignSelection(editor, alignment)}
		/>
	{/each}
	<span class="divider" aria-hidden="true"></span>
	{#each DISTRIBUTIONS as { axis, icon } (axis)}
		<IconButton
			{icon}
			label={DISTRIBUTION_LABELS[axis]}
			disabled={lockReason !== undefined || movableCount < MIN_DISTRIBUTED_COUNT}
			reason={lockReason ?? DISTRIBUTION_REASON}
			onclick={() => distributeSelection(editor, axis)}
		/>
	{/each}
</div>

<style>
	.alignment-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--studio-gap-2) calc(var(--studio-section-padding) - var(--studio-gap-2));
		border-block-end: 1px solid var(--studio-border);
	}

	.divider {
		inline-size: 1px;
		block-size: var(--studio-icon-size);
		background-color: var(--studio-border-strong);
	}
</style>

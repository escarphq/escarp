<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowDownToLine from '@lucide/svelte/icons/arrow-down-to-line';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import ArrowUpToLine from '@lucide/svelte/icons/arrow-up-to-line';
	import { LAYER_SHIFT_LABELS } from '../canvas/actions.ts';
	import type { LayerShift } from '../canvas/layers.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import type { StudioIcon } from '../ui/icon.ts';
	import IconButton from '../ui/IconButton.svelte';

	const session = getStudioSession();
	const { editor } = session;

	const SHIFTS: readonly { shift: LayerShift; icon: StudioIcon }[] = [
		{ shift: 'front', icon: ArrowUpToLine },
		{ shift: 'forward', icon: ArrowUp },
		{ shift: 'backward', icon: ArrowDown },
		{ shift: 'back', icon: ArrowDownToLine }
	];

	const UNSTACKED_REASON = m.studio_layer_order_reason();

	const reason = $derived(
		editor.describeSelectionLock() ??
			(editor.editable ? UNSTACKED_REASON : session.freeLayoutReason())
	);

	function isAvailable(shift: LayerShift): boolean {
		return session.commands.get(`layer-${shift}`)?.isAvailable() ?? false;
	}
</script>

<div class="layer-order" role="group" aria-label={m.studio_layer_order_label()}>
	{#each SHIFTS as { shift, icon } (shift)}
		<IconButton
			{icon}
			size="sm"
			label={LAYER_SHIFT_LABELS[shift]}
			shortcut={session.commands.shortcut(`layer-${shift}`)}
			disabled={!isAvailable(shift)}
			{reason}
			onclick={() => session.commands.run(`layer-${shift}`)}
		/>
	{/each}
</div>

<style>
	.layer-order {
		display: flex;
		gap: var(--studio-gap-1);
	}
</style>

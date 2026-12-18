<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronUp from '@lucide/svelte/icons/chevron-up';
	import ChevronsDown from '@lucide/svelte/icons/chevrons-down';
	import ChevronsUp from '@lucide/svelte/icons/chevrons-up';
	import { LAYER_SHIFT_LABELS } from '../canvas/actions.ts';
	import type { LayerShift } from '../canvas/layers.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import type { StudioIcon } from '../ui/icon.ts';
	import IconButton from '../ui/IconButton.svelte';

	const session = getStudioSession();
	const { editor } = session;

	const SHIFTS: readonly { shift: LayerShift; icon: StudioIcon }[] = [
		{ shift: 'front', icon: ChevronsUp },
		{ shift: 'forward', icon: ChevronUp },
		{ shift: 'backward', icon: ChevronDown },
		{ shift: 'back', icon: ChevronsDown }
	];

	const UNSTACKED_REASON = 'Only elements placed on the canvas have a stacking order.';

	const reason = $derived(editor.editable ? UNSTACKED_REASON : session.freeLayoutReason());

	function isAvailable(shift: LayerShift): boolean {
		return session.commands.get(`layer-${shift}`)?.isAvailable() ?? false;
	}
</script>

<div class="layer-order" role="group" aria-label="Stacking order">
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

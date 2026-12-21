<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import type { Snippet } from 'svelte';
	import { toInlineLabel } from '../inline-label.ts';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';

	interface Props {
		title: string;
		modified: boolean;
		onreset: () => void;
		actions?: Snippet;
		children: Snippet;
	}

	let { title, modified, onreset, actions: extraActions, children }: Props = $props();
</script>

<PanelSection {title}>
	{#snippet actions()}
		{#if modified}
			<IconButton
				icon={RotateCcw}
				label={m.studio_style_reset({ title: toInlineLabel(title) })}
				size="sm"
				onclick={onreset}
			/>
		{/if}
		{@render extraActions?.()}
	{/snippet}
	{@render children()}
</PanelSection>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import CaptionSection from './CaptionSection.svelte';
	import FigureMediaSection from './FigureMediaSection.svelte';
	import { setFigureAlt, setFigureDecorative } from './inspector-actions.ts';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	let { id, node }: Props = $props();

	const { editor } = getStudioSession();

	const ALT_MAX_LENGTH = 1000;
	const DECORATIVE_REASON = 'Decorative figures have no alternative text.';

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
	const decorative = $derived(node.decorative === true);
	const status = $derived.by(() => {
		if (decorative) return { label: 'Decorative, skipped by screen readers', tone: 'muted' };
		if (alt.trim() === '') return { label: 'Missing alternative text', tone: 'missing' };
		return { label: `Described, ${alt.trim().length} characters`, tone: 'ok' };
	});
</script>

<PanelSection title="Accessibility">
	<p class={['status', status.tone]}>{status.label}</p>
	<div class="toggle-row">
		<span class="toggle-label">Decorative</span>
		<Toggle
			label="Decorative"
			checked={decorative}
			onchange={(checked: boolean) => setFigureDecorative(editor, id, checked)}
		/>
	</div>
	<TextField
		label="Alternative text"
		value={alt}
		multiline
		maxlength={ALT_MAX_LENGTH}
		placeholder={decorative ? 'Not needed for decorative figures' : 'Describe what the image shows'}
		disabled={decorative}
		reason={DECORATIVE_REASON}
		oncommit={(value: string) => setFigureAlt(editor, id, value.trim())}
	/>
</PanelSection>

<CaptionSection {id} {node} />
<FigureMediaSection {node} />

<style>
	.status {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		font-size: var(--studio-font-size-sm);
	}

	.status::before {
		content: '';
		flex: none;
		inline-size: var(--studio-gap-3);
		block-size: var(--studio-gap-3);
		border-radius: var(--radius-full);
		background-color: currentColor;
	}

	.ok {
		color: var(--studio-text-muted);
	}

	.ok::before {
		background-color: var(--studio-success);
	}

	.muted {
		color: var(--studio-text-subtle);
	}

	.missing {
		color: var(--studio-danger);
	}

	.toggle-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		min-block-size: var(--studio-field-height);
	}

	.toggle-label {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}
</style>

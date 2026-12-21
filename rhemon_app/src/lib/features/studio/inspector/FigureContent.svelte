<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
	const DECORATIVE_REASON = m.studio_figure_decorative_reason();

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
	const decorative = $derived(node.decorative === true);
	const status = $derived.by(() => {
		if (decorative) return { label: m.studio_figure_status_decorative(), tone: 'muted' };
		if (alt.trim() === '') return { label: m.studio_figure_status_missing(), tone: 'missing' };
		return { label: m.studio_figure_status_described({ count: alt.trim().length }), tone: 'ok' };
	});
</script>

<PanelSection title={m.studio_inspector_accessibility()}>
	<p class={['status', status.tone]}>{status.label}</p>
	<div class="toggle-row">
		<span class="toggle-label">{m.studio_inspector_decorative()}</span>
		<Toggle
			label={m.studio_inspector_decorative()}
			checked={decorative}
			onchange={(checked: boolean) => setFigureDecorative(editor, id, checked)}
		/>
	</div>
	<TextField
		label={m.studio_inspector_alt_text()}
		value={alt}
		multiline
		maxlength={ALT_MAX_LENGTH}
		placeholder={decorative
			? m.studio_figure_placeholder_decorative()
			: m.studio_figure_placeholder_describe()}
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

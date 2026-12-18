<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import { setFigureAlt, setFigureDecorative } from './inspector-actions.ts';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	let { id, node }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const ALT_MAX_LENGTH = 1000;
	const DECORATIVE_REASON = 'Decorative figures have no alternative text.';

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
	const decorative = $derived(node.decorative === true);
	const caption = $derived(toPlainText(node.caption));
	const media = $derived(
		typeof node.media === 'string' ? session.resolveMedia(node.media) : undefined
	);
	const missingAlt = $derived(!decorative && alt.trim() === '');
</script>

<PanelSection title="Accessibility">
	<div class="toggle-row">
		<div class="toggle-text">
			<span class="toggle-label">Decorative</span>
			<span class="toggle-hint">Screen readers skip decorative figures.</span>
		</div>
		<Toggle
			label="Decorative"
			checked={decorative}
			onchange={(checked: boolean) => setFigureDecorative(editor, id, checked)}
		/>
	</div>
	<span class="field-label" aria-hidden="true">Alternative text</span>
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
	{#if missingAlt}
		<p class="warning">Add alternative text or mark the figure as decorative.</p>
	{/if}
</PanelSection>

<PanelSection title="Caption" note="Caption editing arrives with the text editor.">
	<p class={['caption', { empty: caption === '' }]}>{caption || 'No caption'}</p>
</PanelSection>

<PanelSection title="Media">
	{#if media}
		<dl class="facts">
			<dt>Size</dt>
			<dd>{media.width} × {media.height} px</dd>
			<dt>Credit</dt>
			<dd>{media.credit.author}, {media.credit.license}</dd>
		</dl>
	{:else}
		<p class="empty">This media asset is not available in Studio.</p>
	{/if}
</PanelSection>

<style>
	.toggle-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
	}

	.toggle-text {
		display: grid;
		gap: var(--studio-gap-1);
	}

	.field-label {
		margin-block: var(--studio-gap-3) calc(-1 * var(--studio-gap-1));
		color: var(--studio-text-muted);
	}

	.toggle-hint,
	.empty {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.warning {
		color: var(--studio-warning);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.caption {
		padding: var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text-muted);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.caption.empty {
		color: var(--studio-text-subtle);
	}

	.facts {
		display: grid;
		grid-template-columns: var(--studio-field-label-width) minmax(0, 1fr);
		row-gap: var(--studio-gap-3);
		margin: 0;
	}

	dt {
		color: var(--studio-text-muted);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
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

<PanelSection title="Caption">
	<p class={['caption', { empty: caption === '' }]}>{caption || 'No caption'}</p>
	<p class="note">Read-only preview. Caption editing arrives with the text editor.</p>
</PanelSection>

<PanelSection title="Credit">
	{#if media}
		<PropertyList
			properties={[
				{ label: 'Author', value: media.credit.author },
				{ label: 'License', value: media.credit.license }
			]}
		/>
	{:else}
		<p class="note">This media asset is not available in Studio.</p>
	{/if}
</PanelSection>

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

	.caption {
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text-muted);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.caption.empty {
		color: var(--studio-text-subtle);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

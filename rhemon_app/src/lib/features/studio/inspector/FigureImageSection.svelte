<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import { formatAspectRatio } from './media-size.ts';

	interface Props {
		node: DocumentNode;
	}

	let { node }: Props = $props();

	const session = getStudioSession();

	const media = $derived(
		typeof node.media === 'string' ? session.media.store.resolve(node.media) : undefined
	);
	const ratio = $derived(media ? formatAspectRatio(media.width, media.height) : undefined);
</script>

<PanelSection title={m.studio_inspector_image()}>
	{#if media}
		<PropertyList
			properties={[
				{ label: m.studio_figure_source_size(), value: `${media.width} × ${media.height} px` },
				{
					label: m.studio_figure_aspect_ratio(),
					value: ratio ?? m.studio_document_unknown(),
					muted: ratio === undefined
				}
			]}
		/>
	{:else}
		<p class="note">{m.studio_figure_not_available()}</p>
	{/if}
	<ActionButton onclick={() => session.openMediaLibrary()}>
		{m.studio_figure_replace()}
	</ActionButton>
</PanelSection>

<style>
	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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

<PanelSection title="Image">
	{#if media}
		<PropertyList
			properties={[
				{ label: 'Source size', value: `${media.width} × ${media.height} px` },
				{ label: 'Aspect ratio', value: ratio ?? 'Unknown', muted: ratio === undefined }
			]}
		/>
	{:else}
		<p class="note">The image is not available. The Content tab explains why.</p>
	{/if}
	<ActionButton onclick={() => session.openMediaLibrary()}>Replace image…</ActionButton>
</PanelSection>

<style>
	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import { listBackgroundReferences } from '#lib/features/documents/media-references.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { RenderContext } from './context.ts';

	interface Props {
		context: RenderContext;
	}

	let { context }: Props = $props();

	const titleId = $props.id();

	const credits = $derived.by(() => {
		const references = listBackgroundReferences(context.document, context.tree.order);
		return [...new Set(references.map(({ media }) => media))].flatMap((mediaId) => {
			const credit = context.resolveMedia(mediaId)?.credit;
			return credit ? [{ mediaId, credit }] : [];
		});
	});
</script>

{#if credits.length > 0}
	<section class="background-credits" aria-labelledby={titleId}>
		<h2 id={titleId}>{m.reader_background_images()}</h2>
		<ul>
			{#each credits as { mediaId, credit } (mediaId)}
				<li><ImageCreditText {credit} /></li>
			{/each}
		</ul>
	</section>
{/if}

<style>
	.background-credits {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		margin-block-start: var(--space-5);
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	h2 {
		font-size: inherit;
		line-height: inherit;
	}

	ul {
		display: contents;
		list-style: none;
	}

	li :global(a) {
		color: inherit;
		text-decoration-color: var(--color-border);
	}

	li :global(a:hover) {
		color: var(--color-text);
		text-decoration-color: currentColor;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import PreviewMeta from './PreviewMeta.svelte';
	import PreviewTitle from './PreviewTitle.svelte';
	import type { ArticlePreview } from './previews.ts';

	interface Props {
		preview: ArticlePreview;
	}

	let { preview }: Props = $props();
</script>

<li class="entry">
	<PreviewTitle article={preview.article} />
	{#if preview.excerpt}
		<p
			class="excerpt"
			lang={preview.article.language || undefined}
			dir={getContentDirection(preview.article.language)}
		>
			{preview.excerpt}
		</p>
	{/if}
	<PreviewMeta article={preview.article} />
</li>

<style>
	.entry {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: var(--space-1);
	}

	.excerpt {
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		font-family: var(--font-family-reading);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: break-word;
	}
</style>

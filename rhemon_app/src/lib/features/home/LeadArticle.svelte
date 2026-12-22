<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ArticleListImage } from '#lib/features/articles/api.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import HomeSection from './HomeSection.svelte';
	import PreviewCredit from './PreviewCredit.svelte';
	import PreviewMeta from './PreviewMeta.svelte';
	import PreviewPicture from './PreviewPicture.svelte';
	import PreviewTitle from './PreviewTitle.svelte';
	import type { SizeRule } from './picture-sizes.ts';
	import type { ArticlePreview } from './previews.ts';

	interface Props {
		title: string;
		preview: ArticlePreview;
		moreHref?: string;
		moreLabel?: string;
	}

	let { title, preview, moreHref, moreLabel }: Props = $props();

	const LEAD_IMAGE_SIZES: readonly SizeRule[] = [
		{ condition: '(min-width: 67rem)', width: '28rem' },
		{ condition: '(min-width: 48rem)', width: '40vw' },
		{ width: 'calc(100vw - 2rem)' }
	];

	let failedImage = $state<ArticleListImage>();

	const image = $derived(preview.image === failedImage ? undefined : preview.image);
</script>

<HomeSection id="lead" {title} {moreHref} {moreLabel}>
	<div class="lead">
		<div class={['layout', { illustrated: image }]}>
			{#if image}
				<div class="picture">
					<PreviewPicture
						{image}
						sizes={LEAD_IMAGE_SIZES}
						priority
						onfail={() => (failedImage = preview.image)}
					/>
					{#if image.media.credit}
						<PreviewCredit credit={image.media.credit} />
					{/if}
				</div>
			{/if}
			<div class="text">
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
			</div>
		</div>
	</div>
</HomeSection>

<style>
	.lead {
		--preview-title-size: var(--font-size-2xl);

		container: lead / inline-size;
	}

	.layout {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3) var(--space-5);
	}

	.picture,
	.text {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: var(--space-2);
	}

	.text {
		gap: var(--space-3);
	}

	.excerpt {
		max-inline-size: var(--measure-reading);
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
		overflow-wrap: break-word;
	}

	@container lead (width >= 36rem) {
		.illustrated {
			grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
		}
	}
</style>

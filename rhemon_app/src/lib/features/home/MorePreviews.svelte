<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import { PREVIEW_GRID_COLUMNS } from './arrangement.ts';
	import HomeSection from './HomeSection.svelte';
	import IllustratedPreview from './IllustratedPreview.svelte';
	import PlainPreview from './PlainPreview.svelte';
	import type { ArticlePreview } from './previews.ts';

	interface Props {
		illustrated: ArticlePreview[];
		plain: ArticlePreview[];
	}

	let { illustrated, plain }: Props = $props();

	const illustratedSpan = $derived(Math.min(illustrated.length, PREVIEW_GRID_COLUMNS));
	const plainSpan = $derived(
		illustratedSpan === PREVIEW_GRID_COLUMNS
			? PREVIEW_GRID_COLUMNS
			: PREVIEW_GRID_COLUMNS - illustratedSpan
	);
</script>

<HomeSection
	id="recently-updated"
	title={m.home_more_title()}
	moreHref={resolve('/articles')}
	moreLabel={m.home_recent_all()}
>
	<div class="more">
		<div class="previews" style:--illustrated-span={illustratedSpan} style:--plain-span={plainSpan}>
			{#if illustrated.length > 0}
				<ol class="illustrated">
					{#each illustrated as preview (preview.article.id)}
						{#if preview.image}
							<IllustratedPreview {preview} image={preview.image} />
						{/if}
					{/each}
				</ol>
			{/if}
			{#if plain.length > 0}
				<ol class="plain">
					{#each plain as preview (preview.article.id)}
						<PlainPreview {preview} />
					{/each}
				</ol>
			{/if}
		</div>
	</div>
</HomeSection>

<style>
	.more {
		container: more-previews / inline-size;
	}

	.previews {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-6);
	}

	ol {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5) var(--space-6);
		align-content: start;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	@container more-previews (width >= 30rem) {
		ol {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.illustrated {
			row-gap: var(--space-6);
		}
	}

	@container more-previews (width >= 48rem) {
		.previews {
			grid-template-columns: repeat(var(--grid-columns), minmax(0, 1fr));
		}

		.illustrated {
			grid-column: span var(--illustrated-span);
			grid-template-columns: subgrid;
		}

		.plain {
			grid-column: span var(--plain-span);
			grid-template-columns: subgrid;
		}
	}
</style>

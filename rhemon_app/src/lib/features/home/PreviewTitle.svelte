<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import type { ArticleListEntry } from '#lib/features/articles/api.ts';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';

	interface Props {
		article: ArticleListEntry;
	}

	let { article }: Props = $props();

	const titleMissing = $derived(isTitleMissing(article.title));
</script>

<h3 class="preview-title">
	<a
		href={resolveArticlePath(article)}
		lang={titleMissing ? undefined : article.language}
		dir={titleMissing ? undefined : getContentDirection(article.language)}
	>
		{displayArticleTitle(article.title)}
	</a>
</h3>

<style>
	.preview-title {
		font-size: var(--preview-title-size, var(--font-size-md));
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	a {
		text-decoration: none;
	}

	a::after {
		content: '';
		position: absolute;
		inset: 0;
	}

	a:hover {
		text-decoration: underline;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatArticleDate } from '#lib/features/articles/format.ts';
	import SubjectLabel from '#lib/features/articles/SubjectLabel.svelte';
	import type { ArticleSummary } from '#lib/features/articles/types.ts';
	import CitedParagraph from './CitedParagraph.svelte';
	import Infobox from './Infobox.svelte';
	import ReferenceList from './ReferenceList.svelte';
	import TableOfContents from './TableOfContents.svelte';
	import type { PreviewDocument } from './types.ts';

	interface Props {
		summary: ArticleSummary;
		document: PreviewDocument;
	}

	let { summary, document }: Props = $props();

	const citationNumbers = $derived(
		Object.fromEntries(document.references.map((reference, index) => [reference.id, index + 1]))
	);
	const contentsEntries = $derived([
		...document.sections.map(({ id, title }) => ({ id, title })),
		{ id: 'references', title: 'References' }
	]);
</script>

<article class="article-preview">
	<header class="article-header">
		<SubjectLabel subject={summary.subject} />
		<h1>{summary.title}</h1>
		<p class="description">{summary.description}</p>
		<p class="revision">
			Revision {document.revision.number} · Last edited
			<time datetime={document.revision.revisedAt}>
				{formatArticleDate(document.revision.revisedAt)}
			</time>
			by {document.revision.author} · {document.revision.summary}
		</p>
	</header>

	<div class="contents">
		<TableOfContents entries={contentsEntries} />
	</div>

	<div class="infobox">
		<Infobox title={summary.title} facts={document.facts} image={summary.image} />
	</div>

	<div class="body">
		{#each document.lead as paragraph, index (index)}
			<CitedParagraph {paragraph} {citationNumbers} />
		{/each}

		{#each document.sections as section (section.id)}
			<section aria-labelledby={section.id}>
				<h2 id={section.id}>{section.title}</h2>
				{#each section.paragraphs as paragraph, index (index)}
					<CitedParagraph {paragraph} {citationNumbers} />
				{/each}
			</section>
		{/each}

		<section aria-labelledby="references">
			<h2 id="references">References</h2>
			<ReferenceList references={document.references} />
		</section>
	</div>
</article>

<style>
	.article-preview {
		display: grid;
		grid-template-areas:
			'header'
			'infobox'
			'contents'
			'body';
		gap: var(--space-6);
	}

	.article-header {
		grid-area: header;
		display: grid;
		gap: var(--space-2);
		padding-block-end: var(--space-5);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h1 {
		font-size: var(--font-size-title);
		letter-spacing: var(--letter-spacing-tight);
	}

	.description {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
	}

	.revision {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.contents {
		grid-area: contents;
	}

	.infobox {
		grid-area: infobox;
		max-inline-size: 24rem;
	}

	.body {
		grid-area: body;
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
	}

	.body section {
		display: grid;
		gap: var(--space-4);
		margin-block-start: var(--space-4);
	}

	.body h2 {
		scroll-margin-block-start: var(--space-5);
		padding-block-end: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-xl);
	}

	@media (width >= 64rem) {
		.article-preview {
			grid-template-columns: 12rem minmax(0, 1fr) 17rem;
			grid-template-areas:
				'contents header header'
				'contents body infobox';
			column-gap: var(--space-7);
			row-gap: var(--space-6);
		}

		.contents {
			position: sticky;
			inset-block-start: var(--space-5);
			align-self: start;
		}

		.infobox {
			max-inline-size: none;
		}
	}
</style>

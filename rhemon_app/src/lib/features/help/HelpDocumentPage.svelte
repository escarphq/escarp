<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/reader/classic-edition.css';
	import type { Snippet } from 'svelte';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { createFormulaResolver } from '#lib/features/formulas/document-formulas.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { HELP_CATEGORIES } from './categories.ts';
	import HelpEntryLink from './HelpEntryLink.svelte';
	import HelpNavigation from './HelpNavigation.svelte';
	import HelpPage from './HelpPage.svelte';

	import type { HelpDocument, HelpTopic } from './types.ts';

	interface Props {
		helpDocument: HelpDocument;
		topics: HelpTopic[];
		notice?: Snippet;
	}

	let { helpDocument, topics, notice }: Props = $props();
</script>

{#snippet navigation()}
	<HelpNavigation {topics} category={helpDocument.category} entry={helpDocument} />
{/snippet}

{#snippet topicsDisclosure()}
	<details class="topics-disclosure">
		<summary>
			{m.help_topics()}
			<span class="current-topic">{HELP_CATEGORIES[helpDocument.category].title()}</span>
		</summary>
		<HelpNavigation {topics} category={helpDocument.category} entry={helpDocument} untitled />
	</details>
{/snippet}

<HelpPage
	title={helpDocument.title}
	description={helpDocument.summary}
	category={helpDocument.category}
	indexable={!helpDocument.draft}
>
	<div class="help-document">
		{#if notice}
			<div class="beside-margin">{@render notice()}</div>
		{/if}
		<div class="narrow-only">{@render topicsDisclosure()}</div>
		{#key helpDocument.slug}
			<ArticleDocument
				document={helpDocument.document}
				language={getLocale()}
				resolveMedia={() => undefined}
				resolveFormula={createFormulaResolver(helpDocument.formulas)}
				edition="classic"
				margin={navigation}
			/>
		{/key}
		<footer class="beside-margin">
			{#if helpDocument.related.length > 0}
				<section aria-labelledby="related-heading">
					<h2 id="related-heading">{m.help_related()}</h2>
					<ul>
						{#each helpDocument.related as entry (entry.slug)}
							<li><HelpEntryLink {entry} /></li>
						{/each}
					</ul>
				</section>
			{/if}
			<p>
				<InlineMessage message={(date: string) => m.help_updated({ date })}>
					<time datetime={helpDocument.updatedAt}>
						{formatRevisionDate(helpDocument.updatedAt)}
					</time>
				</InlineMessage>
			</p>
		</footer>
	</div>
</HelpPage>

<style>
	.help-document {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	footer {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-md);
	}

	ul {
		display: grid;
		gap: var(--space-1);
		margin-block-start: var(--space-2);
		padding: 0;
		list-style: none;
	}

	footer p {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.topics-disclosure {
		border-block: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
	}

	summary {
		min-block-size: var(--size-control);
		padding-block: var(--space-2);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
	}

	.current-topic {
		margin-inline-start: var(--space-2);
		color: var(--color-text-muted);
		font-weight: var(--font-weight-regular);
	}

	.topics-disclosure :global(.help-navigation) {
		padding-block: 0 var(--space-3);
		border-block-start: 0;
	}

	@container help-page (width >= 64rem) {
		.beside-margin {
			margin-inline-start: calc(var(--size-margin-column) + var(--gap-margin-column));
		}

		.narrow-only {
			display: none;
		}
	}
</style>

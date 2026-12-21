<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { createFormulaResolver } from '#lib/features/formulas/document-formulas.ts';
	import { listContents } from '#lib/features/documents/headings.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import HelpEntryLink from './HelpEntryLink.svelte';
	import HelpPage from './HelpPage.svelte';

	import type { HelpDocument } from './types.ts';

	interface Props {
		helpDocument: HelpDocument;
		notice?: Snippet;
	}

	let { helpDocument, notice }: Props = $props();

	const contents = $derived(
		listContents(helpDocument.document, buildDocumentTree(helpDocument.document))
	);
</script>

<HelpPage
	title={helpDocument.title}
	description={helpDocument.summary}
	category={helpDocument.category}
	indexable={!helpDocument.draft}
>
	<div class="help-document">
		{@render notice?.()}
		{#if contents.length > 0}
			<details>
				<summary>{m.reader_contents()}</summary>
				<ol>
					{#each contents as { headingId, title } (headingId)}
						<li><a href="#{headingId}">{title}</a></li>
					{/each}
				</ol>
			</details>
		{/if}
		{#key helpDocument.slug}
			<ArticleDocument
				document={helpDocument.document}
				language={getLocale()}
				resolveMedia={() => undefined}
				resolveFormula={createFormulaResolver(helpDocument.formulas)}
			/>
		{/key}
		<footer class={{ 'beside-contents': contents.length > 0 }}>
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
		container: help-document / inline-size;
	}

	details {
		padding-inline: var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		font-size: var(--font-size-sm);
	}

	summary {
		padding-block: var(--space-3);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
	}

	ol {
		padding: 0 0 var(--space-2);
		list-style: none;
	}

	li a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
	}

	footer {
		display: grid;
		gap: var(--space-5);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-md);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin-block-start: var(--space-3);
		padding: 0;
		list-style: none;
	}

	footer p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@container help-document (width >= 64rem) {
		details {
			display: none;
		}

		.beside-contents {
			margin-inline-start: calc(var(--size-document-contents) + var(--space-7));
		}
	}
</style>

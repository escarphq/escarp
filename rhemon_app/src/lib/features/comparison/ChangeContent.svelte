<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Change, Fragment } from './api.ts';
	import BeforeAfter from './BeforeAfter.svelte';
	import { describeContentDetails, type SourceTitles } from './content-details.ts';
	import ContentDetailList from './ContentDetailList.svelte';
	import ElementPreview from './ElementPreview.svelte';
	import { toDocumentNode } from './fragments.ts';
	import TextDifference from './TextDifference.svelte';
	import WholeElement from './WholeElement.svelte';

	interface Props {
		change: Change;
		language: string;
		sourceTitles: SourceTitles;
		media: DocumentMedia;
	}

	let { change, language, sourceTitles, media }: Props = $props();

	const details = $derived(
		change.aspect === 'content' ? describeContentDetails(change) : undefined
	);
	const image = $derived(toImage(change.after));
	const previousImage = $derived(details?.imageReplaced ? toImage(change.before) : null);

	function toImage(fragment: Fragment | null) {
		const node = toDocumentNode(fragment);
		return node?.type === 'figure' ? { ...node, caption: undefined } : null;
	}
</script>

{#snippet element(fragment: Fragment | null)}
	{@const node = toDocumentNode(fragment)}
	{#if node}
		<ElementPreview {node} {language} {media} />
	{:else}
		<p class="note">{m.comparison_not_comparable()}</p>
	{/if}
{/snippet}

{#snippet beforeAndAfter()}
	<BeforeAfter>
		{#snippet before()}{@render element(change.before)}{/snippet}
		{#snippet after()}{@render element(change.after)}{/snippet}
	</BeforeAfter>
{/snippet}

{#if change.truncated}
	<p class="note">{m.comparison_change_too_large()}</p>
{:else if change.aspect === 'structure'}
	<p class="note">{m.comparison_position_changed()}</p>
{:else if change.aspect === 'node' && change.action === 'added'}
	<WholeElement action="added">{@render element(change.after)}</WholeElement>
{:else if change.aspect === 'node' && change.action === 'removed'}
	<WholeElement action="removed">{@render element(change.before)}</WholeElement>
{:else if !details}
	{@render beforeAndAfter()}
{:else if change.text === null}
	<p class="note">{m.comparison_text_not_compared()}</p>
{:else}
	{#if previousImage && image}
		<BeforeAfter>
			{#snippet before()}<ElementPreview node={previousImage} {language} {media} />{/snippet}
			{#snippet after()}<ElementPreview node={image} {language} {media} />{/snippet}
		</BeforeAfter>
	{:else if image}
		<ElementPreview node={image} {language} {media} />
	{/if}
	<TextDifference segments={change.text} {language} {sourceTitles} />
{/if}
{#if details && !change.truncated}
	<ContentDetailList {details} {sourceTitles} />
	{#if details.onlyFormatting || change.text === null}
		<details>
			<summary>{m.comparison_show_both()}</summary>
			{@render beforeAndAfter()}
		</details>
	{/if}
{/if}

<style>
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	details {
		font-size: var(--font-size-sm);
	}

	details[open] summary {
		margin-block-end: var(--space-3);
	}

	summary {
		color: var(--color-accent);
		cursor: pointer;
	}
</style>

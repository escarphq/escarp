<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeRecordFailure } from '../audit/failures.ts';
	import { loadArticleVersion } from './article-history.ts';
	import {
		buildDocumentOutline,
		describeElementKind,
		describeOutlineItem,
		findOutlineItems,
		type OutlineItem
	} from './outline.ts';

	interface Props {
		articleId: string;
		revisionId: string;
		elementIds: readonly string[];
		context: string;
		onadd?: (item: OutlineItem) => void;
	}

	let { articleId, revisionId, elementIds, context, onadd }: Props = $props();

	const regionId = $props.id();

	let open = $state(false);
	let items = $state.raw<readonly OutlineItem[] | null>(null);
	let language = $state('');
	let failure = $state<string | null>(null);

	async function load() {
		failure = null;
		const version = await loadArticleVersion(articleId, revisionId);
		if (!version.ok) {
			failure = describeRecordFailure(version.failure);
			return;
		}
		language = version.value.language;
		items = findOutlineItems(buildDocumentOutline(version.value.document), new Set(elementIds));
	}

	function toggle() {
		open = !open;
		if (open && items === null) void load();
	}
</script>

<button
	type="button"
	class="toggle"
	aria-expanded={open}
	aria-controls={open ? regionId : undefined}
	onclick={toggle}
>
	{open ? m.console_redaction_excerpt_hide() : m.console_redaction_excerpt_show()}
	<span class="visually-hidden">{context}</span>
</button>

{#if open}
	<div class="excerpt" id={regionId}>
		{#if failure}
			<p role="alert">{failure} <RetryButton onretry={() => void load()} /></p>
		{:else if items === null}
			<p role="status">{m.console_redaction_version_loading()}</p>
		{:else if items.length === 0}
			<p>{m.console_redaction_excerpt_missing()}</p>
		{:else}
			<ul>
				{#each items as item, index (index)}
					{@const text = describeOutlineItem(item)}
					<li>
						<p class="kind">{describeElementKind(item.kind)}</p>
						<p class="text" lang={language || undefined} dir={getContentDirection(language)}>
							{text || m.console_redaction_no_text()}
						</p>
						{#if onadd && item.selectable}
							<div>
								<Button onclick={() => onadd(item)}>{m.console_redaction_add_element()}</Button>
							</div>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</div>
{/if}

<style>
	.toggle {
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		font-size: var(--font-size-sm);
		text-align: start;
		text-decoration: underline;
		cursor: pointer;
	}

	.excerpt {
		flex-basis: 100%;
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		gap: var(--space-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
	}

	.kind {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.text {
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { isWebLink, type CommentBlock, type CommentMark, type CommentRun } from './body.ts';

	interface Props {
		blocks: readonly CommentBlock[];
	}

	let { blocks }: Props = $props();

	const LINK_RELATIONS = 'nofollow ugc noopener';
</script>

{#snippet marked(text: string, marks: readonly CommentMark[])}
	{#if marks.length === 0}
		{text}
	{:else}
		{@const [mark, ...rest] = marks}
		{#if mark.type === 'link' && isWebLink(mark.href)}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={mark.href} rel={LINK_RELATIONS}>{@render marked(text, rest)}</a>
		{:else if mark.type === 'strong'}
			<strong>{@render marked(text, rest)}</strong>
		{:else if mark.type === 'emphasis'}
			<em>{@render marked(text, rest)}</em>
		{:else if mark.type === 'code'}
			<code>{@render marked(text, rest)}</code>
		{:else}
			{@render marked(text, rest)}
		{/if}
	{/if}
{/snippet}

{#snippet runs(content: readonly CommentRun[])}
	{#each content as run, index (index)}{@render marked(run.text, run.marks)}{/each}
{/snippet}

<div class="body">
	{#each blocks as block, index (index)}
		{#if block.type === 'paragraph'}
			<p dir="auto">{@render runs(block.content)}</p>
		{:else if block.ordered}
			<ol>
				{#each block.items as item, itemIndex (itemIndex)}
					<li dir="auto">{@render runs(item.content)}</li>
				{/each}
			</ol>
		{:else}
			<ul>
				{#each block.items as item, itemIndex (itemIndex)}
					<li dir="auto">{@render runs(item.content)}</li>
				{/each}
			</ul>
		{/if}
	{/each}
</div>

<style>
	.body {
		display: grid;
		gap: var(--space-2);
		max-inline-size: var(--measure-reading);
		overflow-wrap: anywhere;
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-normal);
	}

	p,
	ul,
	ol {
		margin: 0;
	}

	ul,
	ol {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-5);
	}

	code {
		padding-inline: var(--space-1);
		border-radius: var(--radius-sm);
		background-color: var(--color-surface-muted);
		font-size: 0.9em;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveComparisonPath, resolveHistoryPath } from '#lib/features/articles/address.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comparison } from './api.ts';

	interface Props {
		comparison: Comparison;
		nextRevisionId: string | null;
	}

	let { comparison, nextRevisionId }: Props = $props();

	const { article, from, to } = $derived(comparison);
</script>

<nav aria-label={m.comparison_navigation()}>
	{#if from?.parentId}
		<a href={resolveComparisonPath(article, { from: from.parentId, to: from.id })}>
			{m.comparison_previous()}
		</a>
	{/if}
	{#if nextRevisionId}
		<a href={resolveComparisonPath(article, { from: to.id, to: nextRevisionId })}>
			{m.comparison_next()}
		</a>
	{/if}
	<a href={resolveHistoryPath(article, undefined, { from: from?.id, to: to.id })}>
		{m.comparison_choose_other()}
	</a>
</nav>

<style>
	nav {
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-5);
		font-size: var(--font-size-sm);
	}

	a {
		padding-block: var(--space-1);
		text-decoration: none;
	}

	a:hover {
		text-decoration: underline;
	}
</style>

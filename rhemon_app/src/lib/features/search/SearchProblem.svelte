<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_SEARCH_LENGTH, type SearchFailure } from './api.ts';
	import { resolveSearchPath } from './links.ts';

	interface Props {
		failure: SearchFailure;
		query: string;
		onretry: () => void;
	}

	let { failure, query, onretry }: Props = $props();

	const PROBLEMS: Record<SearchFailure, { title: () => string; text: () => string }> = {
		'invalid-search': {
			title: m.search_invalid_title,
			text: () => m.search_invalid_text({ max: MAX_SEARCH_LENGTH })
		},
		'invalid-page': {
			title: m.search_invalid_page_title,
			text: m.search_invalid_page_text
		},
		busy: {
			title: m.search_busy_title,
			text: m.search_busy_text
		},
		'not-configured': {
			title: m.search_not_configured_title,
			text: m.search_not_configured_text
		},
		unavailable: {
			title: m.search_unavailable_title,
			text: m.search_unavailable_text
		}
	};

	const problem = $derived(PROBLEMS[failure]);
</script>

<h2>{problem.title()}</h2>
<p>{problem.text()}</p>
{#if failure === 'invalid-page'}
	<p><a href={resolveSearchPath(query)}>{m.search_go_first_page()}</a></p>
{:else if failure !== 'invalid-search'}
	<p class="actions">
		{#if failure !== 'not-configured'}
			<RetryButton {onretry} />
		{/if}
		<a href={resolve('/articles')}>{m.search_browse_recent()}</a>
	</p>
{/if}

<style>
	h2 {
		font-size: var(--font-size-section);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
	}
</style>

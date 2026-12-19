<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { MAX_SEARCH_LENGTH, type SearchFailure } from './api.ts';
	import { resolveSearchPath } from './links.ts';

	interface Props {
		failure: SearchFailure;
		query: string;
		onretry: () => void;
	}

	let { failure, query, onretry }: Props = $props();

	const PROBLEMS: Record<SearchFailure, { title: string; text: string }> = {
		'invalid-search': {
			title: 'This search is not possible',
			text: `Enter at least one visible character and no more than ${MAX_SEARCH_LENGTH} characters.`
		},
		'invalid-page': {
			title: 'This page of results is no longer available',
			text: 'The link may be incomplete or out of date.'
		},
		busy: {
			title: 'Search is busy',
			text: 'Too many searches are running right now. Try again in a moment.'
		},
		'not-configured': {
			title: 'Search is not set up here',
			text: 'This Escarp site does not offer article search. You can still read and browse its articles.'
		},
		unavailable: {
			title: 'Search is temporarily unavailable',
			text: 'Your search could not be completed. You can still read and browse articles.'
		}
	};

	const problem = $derived(PROBLEMS[failure]);
</script>

<h2>{problem.title}</h2>
<p>{problem.text}</p>
{#if failure === 'invalid-page'}
	<p><a href={resolveSearchPath(query)}>Go to the first page of results</a></p>
{:else if failure !== 'invalid-search'}
	<p class="actions">
		{#if failure !== 'not-configured'}
			<RetryButton {onretry} />
		{/if}
		<a href={resolve('/articles')}>Browse recently updated articles</a>
	</p>
{/if}

<style>
	h2 {
		font-size: var(--font-size-lg);
	}

	p {
		color: var(--color-text-muted);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
	}
</style>

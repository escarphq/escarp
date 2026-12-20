<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Check from '@lucide/svelte/icons/check';
	import X from '@lucide/svelte/icons/x';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import { matchesLanguageQuery, type NamedVersion } from './language-versions.ts';

	interface Props {
		versions: readonly NamedVersion[];
		currentId: string;
		onclose: () => void;
	}

	let { versions, currentId, onclose }: Props = $props();

	const titleId = $props.id();

	let dialog = $state<HTMLDialogElement>();
	let query = $state('');

	const matches = $derived(versions.filter((version) => matchesLanguageQuery(version, query)));
	const searching = $derived(query.trim() !== '');

	onMount(() => {
		dialog?.showModal();
	});
</script>

<dialog
	bind:this={dialog}
	aria-labelledby={titleId}
	{onclose}
	onclick={(event) => {
		if (event.target === dialog) dialog?.close();
	}}
>
	<div class="layout">
		<header>
			<h2 id={titleId}>{m.article_versions_all({ count: versions.length })}</h2>
			<button
				type="button"
				class="close"
				aria-label={m.article_versions_close()}
				onclick={() => dialog?.close()}
			>
				<X class="icon" aria-hidden="true" />
			</button>
		</header>
		<div class="search">
			<TextField label={m.article_versions_search()} type="search" bind:value={query} autofocus />
			<p class="status" role="status">
				{searching ? m.article_versions_matches({ count: matches.length }) : ''}
			</p>
		</div>
		<ul>
			{#each matches as version (version.articleId)}
				<li>
					<a
						href={resolveArticlePath(version)}
						hreflang={version.language}
						aria-current={version.articleId === currentId ? 'page' : undefined}
					>
						<span lang={version.language} dir={getContentDirection(version.language)}>
							{version.ownName}
						</span>
						{#if version.localName !== version.ownName}
							<span class="local-name">{version.localName}</span>
						{/if}
						{#if version.articleId === currentId}
							<Check class="icon" aria-hidden="true" />
						{/if}
					</a>
				</li>
			{/each}
		</ul>
	</div>
</dialog>

<style>
	dialog {
		inline-size: min(var(--size-languages-dialog), 100vw - var(--space-6));
		max-inline-size: none;
		block-size: min(var(--size-languages-dialog-height), 100dvh - var(--space-6));
		max-block-size: none;
		margin: auto;
		padding: 0;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-lg);
		background-color: var(--color-surface);
		color: var(--color-text);
		box-shadow: var(--shadow-md);
		overflow: hidden;
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	.layout {
		display: flex;
		flex-direction: column;
		block-size: 100%;
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		padding: var(--space-3) var(--space-3) 0 var(--space-5);
	}

	h2 {
		font-size: var(--font-size-lg);
		overflow-wrap: anywhere;
	}

	.close {
		display: inline-grid;
		place-items: center;
		flex: none;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		border: 0;
		border-radius: var(--radius-md);
		background-color: transparent;
		color: var(--color-text-muted);
		cursor: pointer;
	}

	.close:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.search {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-5) var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.status {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.status:empty {
		display: none;
	}

	ul {
		flex: 1;
		margin: 0;
		padding: var(--space-2);
		overflow-y: auto;
		overscroll-behavior: contain;
		list-style: none;
	}

	a {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0 var(--space-4);
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border-radius: var(--radius-sm);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
		text-decoration: none;
	}

	a:hover,
	a:focus-visible {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	a:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	.local-name {
		margin-inline-start: auto;
		color: var(--color-text-muted);
		font-weight: var(--font-weight-regular);
	}

	dialog :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	[aria-current] :global(.icon) {
		margin-inline-start: auto;
	}

	[aria-current] .local-name + :global(.icon) {
		margin-inline-start: 0;
	}
</style>

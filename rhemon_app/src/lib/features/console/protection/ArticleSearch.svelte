<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import type { LinkCandidate } from '#lib/features/articles/link-candidates.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import { MAX_SEARCH_LENGTH } from '#lib/features/search/api.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ArticleTitle from './ArticleTitle.svelte';
	import { findArticles } from './find-articles.ts';

	let form = $state<HTMLFormElement>();
	let input = $state('');
	let inputError = $state<string>();
	let searching = $state(false);
	let failed = $state(false);
	let found = $state.raw<LinkCandidate[] | null>(null);

	async function search(event: SubmitEvent) {
		event.preventDefault();
		if (searching) return;
		inputError = input.trim() === '' ? m.console_protection_search_missing() : undefined;
		if (inputError) {
			await focusFirstInvalidField(form);
			return;
		}
		searching = true;
		failed = false;
		const result = await findArticles(fetch, input);
		searching = false;
		failed = !result.ok;
		found = result.ok ? result.candidates : null;
	}
</script>

<form bind:this={form} role="search" novalidate onsubmit={search}>
	<div class="query">
		<TextField
			label={m.console_protection_search_label()}
			hint={m.console_protection_search_hint()}
			bind:value={input}
			error={inputError}
			maxlength={MAX_SEARCH_LENGTH}
			autocomplete="off"
		/>
	</div>
	<Button type="submit" pending={searching}>{m.console_protection_search_submit()}</Button>
</form>
{#if failed}
	<FormAlert
		title={m.console_protection_search_failed()}
		message={m.console_protection_search_failed_text()}
	/>
{/if}
<p class="count" role="status">
	{#if found}
		{found.length === 0
			? m.console_protection_search_none()
			: m.console_protection_search_found({ count: found.length })}
	{/if}
</p>
{#if found && found.length > 0}
	<ul aria-label={m.console_protection_search_results()}>
		{#each found as article (article.id)}
			<li>
				<a href={resolve('/console/protection/[article]', { article: article.id })}>
					<ArticleTitle title={article.title} language={article.language} />
				</a>
				{#if article.language}
					<span class="language">{formatLanguageName(article.language)}</span>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

<style>
	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3);
		max-inline-size: var(--size-settings-content);
	}

	.query {
		flex: 1 1 var(--size-settings-label);
		min-inline-size: 0;
	}

	@media (width >= 30rem) {
		form > :global(button) {
			margin-block-start: calc(1lh + var(--space-1));
		}
	}

	.count,
	.language {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.count:empty {
		position: absolute;
	}

	ul {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		padding-block: var(--space-3);
		overflow-wrap: anywhere;
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	a {
		font-weight: var(--font-weight-medium);
	}
</style>

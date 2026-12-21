<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import { loadPublicProfile, loadPublicProfileDocument } from '#lib/features/profiles/api.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeRecordFailure } from '../audit/failures.ts';
	import {
		findArticleCandidates,
		loadArticleHistory,
		type ArticleCandidate
	} from './article-history.ts';
	import ChoiceOption from './ChoiceOption.svelte';
	import {
		createArticleSubject,
		createProfileSubject,
		readUsernameInput,
		type RedactionSubject
	} from './subject.ts';

	interface Props {
		articleId: string | null;
		onselect: (subject: RedactionSubject) => void;
	}

	let { articleId, onselect }: Props = $props();

	const kindName = $props.id();

	let kind = $state<'article' | 'profile'>('article');
	let query = $state('');
	let queryError = $state<string>();
	let busy = $state(false);
	let selectingId = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let searchFailed = $state(false);
	let candidates = $state.raw<ArticleCandidate[] | null>(null);
	let form = $state<HTMLFormElement>();

	onMount(() => {
		if (articleId !== null) void selectArticle(articleId);
	});

	function reset() {
		queryError = undefined;
		failure = null;
		searchFailed = false;
		candidates = null;
	}

	function switchKind(next: typeof kind) {
		kind = next;
		query = '';
		reset();
	}

	async function rejectQuery(message: string) {
		queryError = message;
		await tick();
		form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy || selectingId !== null) return;
		reset();
		if (query.trim() === '') {
			await rejectQuery(
				kind === 'article'
					? m.console_redaction_article_missing()
					: m.console_redaction_username_missing()
			);
			return;
		}
		busy = true;
		if (kind === 'article') await searchArticle();
		else await selectProfile();
		busy = false;
	}

	async function searchArticle() {
		const search = await findArticleCandidates(query);
		candidates = search.candidates;
		searchFailed = search.searchFailed;
		if (search.failure) failure = describeRecordFailure(search.failure);
	}

	async function selectArticle(id: string) {
		if (selectingId !== null) return;
		selectingId = id;
		failure = null;
		const history = await loadArticleHistory(id);
		selectingId = null;
		if (history.ok) onselect(createArticleSubject(history.value));
		else failure = describeSubjectFailure(history.failure, m.console_redaction_article_not_found());
	}

	async function selectProfile() {
		const username = readUsernameInput(query);
		const [profile, document] = await Promise.all([
			loadPublicProfile(fetch, username),
			loadPublicProfileDocument(fetch, username)
		]);
		if (!profile.ok) {
			failure = describeSubjectFailure(profile.failure, m.console_redaction_profile_not_found());
		} else if (document.status === 'unavailable') {
			failure = m.console_redaction_profile_document_failed();
		} else {
			onselect(createProfileSubject(profile.value, document));
		}
	}

	function describeSubjectFailure(problem: ApiFailure, missing: string): string {
		return problem.kind === 'error' && problem.status === 404
			? missing
			: describeRecordFailure(problem);
	}
</script>

<form method="post" novalidate bind:this={form} onsubmit={submit} aria-busy={busy}>
	<fieldset>
		<legend>{m.console_redaction_subject_legend()}</legend>
		<ChoiceOption
			type="radio"
			name={kindName}
			checked={kind === 'article'}
			onchange={() => switchKind('article')}
		>
			{m.console_redaction_subject_article()}
		</ChoiceOption>
		<ChoiceOption
			type="radio"
			name={kindName}
			checked={kind === 'profile'}
			onchange={() => switchKind('profile')}
		>
			{m.console_redaction_subject_profile()}
		</ChoiceOption>
	</fieldset>
	<div class="query">
		{#if kind === 'article'}
			<TextField
				label={m.console_redaction_article_query()}
				hint={m.console_redaction_article_query_hint()}
				bind:value={query}
				error={queryError}
				autocomplete="off"
				spellcheck="false"
			/>
		{:else}
			<TextField
				label={m.console_redaction_username()}
				hint={m.console_redaction_username_hint()}
				bind:value={query}
				error={queryError}
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
			/>
		{/if}
	</div>
	<div>
		<Button type="submit" variant="primary" pending={busy}>
			{kind === 'article' ? m.console_redaction_find_article() : m.console_redaction_open_profile()}
		</Button>
	</div>
</form>

{#if failure}
	<FormAlert title={m.console_redaction_subject_failed()} message={failure} />
{/if}

<div class="status" role="status">
	{#if selectingId !== null}
		<p>{m.console_redaction_history_loading()}</p>
	{:else if candidates}
		{#if searchFailed}
			<p>{m.console_redaction_search_failed()}</p>
		{/if}
		{#if candidates.length > 0}
			<p>{m.language_versions_link_found({ count: candidates.length })}</p>
		{:else if !searchFailed && failure === null}
			<p>{m.console_redaction_no_candidates()}</p>
		{/if}
	{/if}
</div>

{#if candidates && candidates.length > 0}
	<ul aria-label={m.console_redaction_candidates()}>
		{#each candidates as candidate (candidate.id)}
			{@const missing = isTitleMissing(candidate.title)}
			<li>
				<span class="candidate">
					<span
						class="title"
						lang={missing ? undefined : candidate.language || undefined}
						dir={missing ? undefined : getContentDirection(candidate.language)}
					>
						{displayArticleTitle(candidate.title)}
					</span>
					{#if candidate.language}
						<span class="language">{formatLanguageName(candidate.language)}</span>
					{/if}
				</span>
				<Button
					pending={selectingId === candidate.id}
					aria-label={m.console_redaction_choose_article({
						title: displayArticleTitle(candidate.title)
					})}
					onclick={() => void selectArticle(candidate.id)}
				>
					{m.console_redaction_choose()}
				</Button>
			</li>
		{/each}
	</ul>
{/if}

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}

	fieldset {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	legend {
		margin-block-end: var(--space-1);
		padding: 0;
		font-weight: var(--font-weight-medium);
	}

	.query {
		max-inline-size: var(--size-header-search);
	}

	.status {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.status:empty {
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
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.candidate {
		display: grid;
		flex: 1 1 var(--size-settings-navigation);
		min-inline-size: 0;
	}

	.title {
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
	}

	.language {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>

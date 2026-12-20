<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { draftApi } from '#lib/features/drafts/api.ts';
	import { resolveDraftPath, type DraftEntry } from '../drafts/draft-entries.ts';
	import { describeLanguage } from '../drafts/languages.ts';
	import { localDrafts } from '../drafts/local-drafts.ts';
	import { UNTITLED } from '../session/document-info.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import LanguagePicker from './LanguagePicker.svelte';
	import { isTranslationLanguage, resolveNewTranslationPath } from './new-translation.ts';
	import {
		describeRelatedLanguages,
		describeTranslatedLanguages,
		describeUnavailableLanguages,
		listDraftsInLanguage,
		loadTranslationStart,
		type TranslationServices,
		type TranslationStart,
		type TranslationStartLoad
	} from './translation-start.ts';

	interface Props {
		articleId: string;
		initialLanguage?: string;
		hasUnsavedChanges?: boolean;
		services?: TranslationServices;
		onopen: (path: string) => void;
		onsetlanguage: () => void;
		oncancel?: () => void;
	}

	let {
		articleId,
		initialLanguage,
		hasUnsavedChanges = false,
		services = { fetch, api: draftApi, local: localDrafts },
		onopen,
		onsetlanguage,
		oncancel
	}: Props = $props();

	let load = $state.raw<TranslationStartLoad | undefined>();
	let language = $state<string | undefined>();
	let existing = $state.raw<readonly DraftEntry[]>([]);

	async function refresh() {
		load = undefined;
		const loaded = await loadTranslationStart(articleId, services);
		if (loaded.kind === 'ready') language ??= readInitialLanguage(loaded.start);
		load = loaded;
	}

	function readInitialLanguage(start: TranslationStart): string | undefined {
		const requested = untrack(() => initialLanguage) ?? null;
		return isTranslationLanguage(requested) && !describeUnavailableLanguages(start).has(requested)
			? requested
			: undefined;
	}

	function create(event: SubmitEvent, start: TranslationStart) {
		event.preventDefault();
		if (language === undefined) return;
		existing = listDraftsInLanguage(start, language);
		if (existing.length === 0) startNew(start, language);
	}

	function startNew({ original }: TranslationStart, chosen: string) {
		onopen(resolveNewTranslationPath(original, chosen));
	}

	onMount(() => void refresh());
</script>

{#snippet cancel()}
	{#if oncancel}
		<ActionButton onclick={oncancel}>Cancel</ActionButton>
	{/if}
{/snippet}

{#if !load}
	<p role="status">Loading the article…</p>
{:else if load.kind === 'signed-out'}
	<p>Sign in to create a translation. Your draft is saved to your account.</p>
	<div class="actions">
		{@render cancel()}
		<a href={resolve('/login')} target="_blank">Sign in in a new tab</a>
		<ActionButton primary onclick={() => void refresh()}>Continue</ActionButton>
	</div>
{:else if load.kind === 'failed'}
	<p role="alert">The article could not be loaded. Nothing was created.</p>
	<div class="actions">
		{@render cancel()}
		<ActionButton primary onclick={() => void refresh()}>Try again</ActionButton>
	</div>
{:else if load.kind === 'language-required'}
	<p>
		The language of “{load.title}” is not specified. Set it first, then you can create a
		translation.
	</p>
	<div class="actions">
		{@render cancel()}
		<ActionButton primary onclick={onsetlanguage}>Set language…</ActionButton>
	</div>
{:else if existing.length > 0 && language !== undefined}
	{@const { start } = load}
	{@const chosen = language}
	{@const [latest, ...others] = existing}
	<p>
		{#if others.length === 0}
			You already have a draft of this article in {describeLanguage(chosen)}, last changed
			{formatRevisionTimestamp(latest.updatedAt)}.
		{:else}
			You already have {existing.length} drafts of this article in {describeLanguage(chosen)}.
		{/if}
	</p>
	{#if others.length > 0}
		<ul aria-label="Your {describeLanguage(chosen)} drafts">
			{#each existing as entry (entry.key)}
				<li>
					<button type="button" onclick={() => onopen(resolveDraftPath(entry.location))}>
						<span class="title">{entry.title || UNTITLED}</span>
						<span class="detail">{formatRevisionTimestamp(entry.updatedAt)}</span>
					</button>
				</li>
			{/each}
		</ul>
	{/if}
	<div class="actions">
		<ActionButton onclick={() => (existing = [])}>Back</ActionButton>
		<ActionButton onclick={() => startNew(start, chosen)}>Start a new one</ActionButton>
		<ActionButton primary onclick={() => onopen(resolveDraftPath(latest.location))}>
			{others.length === 0 ? 'Continue draft' : 'Continue latest draft'}
		</ActionButton>
	</div>
{:else}
	{@const { start } = load}
	{@const { original } = start}
	<form onsubmit={(event) => create(event, start)}>
		<div class="original">
			<span class="detail">Original article</span>
			<strong>{original.title}</strong>
			<span class="detail">
				{describeLanguage(original.language)} · Published version of
				{formatRevisionTimestamp(original.revision.createdAt)}
			</span>
		</div>
		<LanguagePicker
			label="Translate into"
			value={language}
			unavailable={describeUnavailableLanguages(start)}
			hint={language === undefined
				? describeTranslatedLanguages(start.translatedLanguages)
				: (describeRelatedLanguages(start, language) ??
					describeTranslatedLanguages(start.translatedLanguages))}
			onchange={(chosen: string | undefined) => (language = chosen)}
		/>
		<p>
			Studio opens a copy with the same content, design, images and sources as a new article. The
			original stays unchanged.
		</p>
		{#if hasUnsavedChanges || start.hasUnpublishedChanges}
			<p class="warning">Your unpublished changes to “{original.title}” are not included.</p>
		{/if}
		<div class="actions">
			{@render cancel()}
			<ActionButton type="submit" primary disabled={language === undefined}>
				{language === undefined
					? 'Create translation'
					: `Create ${describeLanguage(language)} translation`}
			</ActionButton>
		</div>
	</form>
{/if}

<style>
	form {
		display: grid;
		gap: var(--studio-gap-5);
	}

	.original {
		display: grid;
		gap: var(--studio-gap-1);
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		overflow-wrap: anywhere;
	}

	.original strong {
		font-size: var(--studio-font-size-title);
	}

	.detail {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.warning {
		color: var(--studio-warning);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--studio-gap-3);
		margin-block-start: var(--studio-gap-3);
	}

	.actions a {
		color: var(--studio-accent-text);
	}

	ul {
		display: grid;
		max-block-size: 13rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
	}

	li button {
		display: grid;
		gap: var(--studio-gap-1);
		inline-size: 100%;
		padding: var(--studio-gap-4);
		border: 0;
		border-radius: var(--studio-radius);
		background: none;
		color: var(--studio-text);
		text-align: start;
	}

	li button:hover,
	li button:focus-visible {
		background-color: var(--studio-hover);
	}

	.title {
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}
</style>

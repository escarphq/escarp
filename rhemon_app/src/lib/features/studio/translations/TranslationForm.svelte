<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount, untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import { draftApi } from '#lib/features/drafts/api.ts';
	import { resolveDraftPath, type DraftEntry } from '../drafts/draft-entries.ts';
	import { describeLanguage } from '../drafts/languages.ts';
	import { localDrafts } from '../drafts/local-drafts.ts';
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
		<ActionButton onclick={oncancel}>{m.studio_action_cancel()}</ActionButton>
	{/if}
{/snippet}

{#if !load}
	<p role="status">{m.studio_translation_loading()}</p>
{:else if load.kind === 'signed-out'}
	<p>{m.studio_translation_sign_in()}</p>
	<div class="actions">
		{@render cancel()}
		{#if oncancel}
			<a href={resolve('/login')} target="_blank">{m.studio_action_sign_in_new_tab()}</a>
		{:else}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={resolveSignInPath(`${page.url.pathname}${page.url.search}`)}>
				{m.studio_action_sign_in()}
			</a>
		{/if}
		<ActionButton primary onclick={() => void refresh()}>{m.studio_action_continue()}</ActionButton>
	</div>
{:else if load.kind === 'failed'}
	<p role="alert">{m.studio_translation_load_failed()}</p>
	<div class="actions">
		{@render cancel()}
		<ActionButton primary onclick={() => void refresh()}>
			{m.studio_action_try_again()}
		</ActionButton>
	</div>
{:else if load.kind === 'language-required'}
	<p>
		{m.studio_translation_language_required({ title: displayArticleTitle(load.title) })}
	</p>
	<div class="actions">
		{@render cancel()}
		<ActionButton primary onclick={onsetlanguage}>
			{m.studio_translation_set_language()}
		</ActionButton>
	</div>
{:else if existing.length > 0 && language !== undefined}
	{@const { start } = load}
	{@const chosen = language}
	{@const [latest, ...others] = existing}
	<p>
		{#if others.length === 0}
			{m.studio_translation_existing_one({
				language: describeLanguage(chosen),
				date: formatRevisionTimestamp(latest.updatedAt)
			})}
		{:else}
			{m.studio_translation_existing_many({
				count: existing.length,
				language: describeLanguage(chosen)
			})}
		{/if}
	</p>
	{#if others.length > 0}
		<ul aria-label={m.studio_translation_existing_label({ language: describeLanguage(chosen) })}>
			{#each existing as entry (entry.key)}
				<li>
					<button type="button" onclick={() => onopen(resolveDraftPath(entry.location))}>
						<span class="title">{entry.title || m.studio_untitled()}</span>
						<span class="detail">{formatRevisionTimestamp(entry.updatedAt)}</span>
					</button>
				</li>
			{/each}
		</ul>
	{/if}
	<div class="actions">
		<ActionButton onclick={() => (existing = [])}>{m.studio_action_back()}</ActionButton>
		<ActionButton onclick={() => startNew(start, chosen)}>
			{m.studio_translation_start_new()}
		</ActionButton>
		<ActionButton primary onclick={() => onopen(resolveDraftPath(latest.location))}>
			{others.length === 0
				? m.studio_translation_continue_draft()
				: m.studio_translation_continue_latest()}
		</ActionButton>
	</div>
{:else}
	{@const { start } = load}
	{@const { original } = start}
	<form onsubmit={(event) => create(event, start)}>
		<div class="original">
			<span class="detail">{m.studio_translation_original_article()}</span>
			<strong>{displayArticleTitle(original.title)}</strong>
			<span class="detail">
				{describeLanguage(original.language)} · {m.studio_translation_published_version({
					date: formatRevisionTimestamp(original.revision.createdAt)
				})}
			</span>
		</div>
		<LanguagePicker
			label={m.studio_translation_translate_into()}
			value={language}
			unavailable={describeUnavailableLanguages(start)}
			hint={language === undefined
				? describeTranslatedLanguages(start.translatedLanguages)
				: (describeRelatedLanguages(start, language) ??
					describeTranslatedLanguages(start.translatedLanguages))}
			onchange={(chosen: string | undefined) => (language = chosen)}
		/>
		<p>
			{m.studio_translation_copy_note()}
		</p>
		{#if hasUnsavedChanges || start.hasUnpublishedChanges}
			<p class="warning">
				{m.studio_translation_unpublished_note({ title: displayArticleTitle(original.title) })}
			</p>
		{/if}
		<div class="actions">
			{@render cancel()}
			<ActionButton type="submit" primary disabled={language === undefined}>
				{language === undefined
					? m.studio_command_create_translation()
					: m.studio_translation_create_language({ language: describeLanguage(language) })}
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
		padding: var(--studio-original-padding, var(--studio-gap-4) var(--studio-gap-5));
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

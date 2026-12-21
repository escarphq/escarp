<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
	import { describeLanguage } from '#lib/features/studio/drafts/languages.ts';
	import { normalizeLinkHref } from '#lib/features/studio/text/commands.ts';
	import type { TextEditor } from '#lib/features/studio/text/text-editor.svelte.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import Dialog from '#lib/features/studio/ui/Dialog.svelte';
	import DialogField from '#lib/features/studio/ui/DialogField.svelte';
	import Segmented from '#lib/features/studio/ui/Segmented.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { findArticleLinks, type ArticleLink, type ArticleLinkSearch } from './article-links.ts';
	import { applyLink, needsLinkText, removeLink } from './link-marks.ts';

	interface Props {
		textEditor: TextEditor;
	}

	type Mode = 'address' | 'article';

	const MODES: readonly { value: Mode; label: string }[] = [
		{ value: 'address', label: m.simple_link_mode_address() },
		{ value: 'article', label: m.simple_link_mode_article() }
	];

	let { textEditor }: Props = $props();

	const formId = $props.id();
	const { current, textRequired } = untrack(() => ({
		current: textEditor.linkDraft ?? '',
		textRequired: needsLinkText(textEditor)
	}));

	let dialog: HTMLDialogElement | undefined = $state();
	let mode = $state<Mode>('address');
	let address = $state(current);
	let text = $state('');
	let invalid = $state(false);
	let query = $state('');
	let searching = $state(false);
	let result = $state.raw<ArticleLinkSearch | undefined>();

	function finish(href: string, fallbackText: string) {
		const label = collapseControlCharacters(text).trim() || fallbackText;
		dialog?.close();
		applyLink(textEditor, href, label);
	}

	function submitAddress(event: SubmitEvent) {
		event.preventDefault();
		const href = normalizeLinkHref(address);
		invalid = href === undefined;
		if (href !== undefined) finish(href, href);
	}

	async function search(event: SubmitEvent) {
		event.preventDefault();
		if (query.trim() === '' || searching) return;
		searching = true;
		result = await findArticleLinks(fetch, query);
		searching = false;
	}

	function choose(link: ArticleLink) {
		finish(link.href, link.title);
	}

	function remove() {
		dialog?.close();
		removeLink(textEditor);
	}
</script>

<Dialog
	bind:element={dialog}
	title={current === '' ? m.simple_link_add_title() : m.simple_link_edit_title()}
	onclose={() => textEditor.closeLink()}
>
	<div class="modes">
		<Segmented
			label={m.simple_link_mode()}
			options={MODES}
			value={mode}
			onchange={(next: Mode) => (mode = next)}
		/>
	</div>
	{#if textRequired}
		<DialogField label={m.simple_link_text()} hint={m.simple_link_text_hint()} bind:value={text} />
	{/if}
	{#if mode === 'address'}
		<form id={formId} novalidate onsubmit={submitAddress}>
			<DialogField
				label={m.studio_format_link_address()}
				type="url"
				placeholder="https://"
				autofocus
				error={invalid ? m.studio_format_invalid_link() : undefined}
				oninput={() => (invalid = false)}
				bind:value={address}
			/>
		</form>
	{:else}
		<form class="search" onsubmit={(event) => void search(event)}>
			<DialogField
				label={m.simple_link_search()}
				hint={m.simple_link_search_hint()}
				type="search"
				bind:value={query}
			/>
			<div>
				<ActionButton type="submit" disabled={searching}>{m.simple_link_search_run()}</ActionButton>
			</div>
		</form>
		<div class="results" role="status">
			{#if searching}
				<p class="note">{m.simple_link_searching()}</p>
			{:else if result && !result.ok}
				<p class="problem">{m.simple_link_search_failed()}</p>
			{:else if result?.ok && result.links.length === 0}
				<p class="note">{m.simple_link_no_match()}</p>
			{/if}
		</div>
		{#if !searching && result?.ok && result.links.length > 0}
			<ul>
				{#each result.links as link (link.id)}
					<li>
						<button type="button" onclick={() => choose(link)}>
							<span lang={link.language} dir={getContentDirection(link.language)}>
								{link.title}
							</span>
							{#if link.language !== ''}
								<span class="note">{describeLanguage(link.language)}</span>
							{/if}
						</button>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
	{#snippet actions()}
		{#if current !== ''}
			<ActionButton onclick={remove}>{m.simple_link_remove()}</ActionButton>
		{/if}
		<ActionButton onclick={() => dialog?.close()}>{m.studio_action_cancel()}</ActionButton>
		{#if mode === 'address'}
			<ActionButton type="submit" form={formId} primary>{m.simple_link_apply()}</ActionButton>
		{/if}
	{/snippet}
</Dialog>

<style>
	.modes,
	.search,
	ul {
		display: grid;
		gap: var(--space-3);
	}

	ul {
		gap: 0;
		max-block-size: 16rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
	}

	li button {
		display: grid;
		inline-size: 100%;
		padding: var(--space-2);
		border-radius: var(--radius-sm);
		overflow-wrap: anywhere;
		text-align: start;
	}

	li button:hover {
		background-color: var(--color-surface-muted);
	}

	.results:empty {
		display: none;
	}

	.note {
		color: var(--color-text-muted);
	}

	.problem {
		color: var(--color-danger);
	}
</style>

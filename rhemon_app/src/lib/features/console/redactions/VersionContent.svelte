<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { isSupportedSchema } from '#lib/features/documents/schema.ts';
	import type { ArticleDocument } from '#lib/features/documents/types.ts';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import {
		createMediaResolver,
		resolveDocumentMedia,
		type DocumentMedia
	} from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeRecordFailure } from '../audit/failures.ts';
	import { loadArticleVersion, type ArticleHistory } from './article-history.ts';
	import ElementOutline from './ElementOutline.svelte';
	import { describeVersion, formatVersionTime } from './format.ts';
	import {
		buildDocumentOutline,
		listOutlineMedia,
		type DocumentOutline,
		type OutlineItem
	} from './outline.ts';
	import type { SelectedElement } from './selection.svelte.ts';

	interface Props {
		history: ArticleHistory;
		elements: ReadonlyMap<string, SelectedElement> | null;
		ontoggle: (item: OutlineItem, version: string) => void;
		onmedia: (items: readonly OutlineItem[], media: DocumentMedia) => void;
	}

	let { history, elements, ontoggle, onmedia }: Props = $props();

	let versionId = $state('');
	let loading = $state(false);
	let failure = $state<string | null>(null);
	let supported = $state(true);
	let outline = $state.raw<DocumentOutline | null>(null);
	let media = $state.raw<DocumentMedia>({});
	let language = $state('');
	let request = 0;

	const position = $derived(history.versions.findIndex(({ id }) => id === versionId));
	const version = $derived(history.versions.at(position));
	const resolveMedia = $derived(createMediaResolver(media));
	const options = $derived(
		history.versions.map((entry) => ({
			value: entry.id,
			label: describeVersion(entry, history.headRevisionId)
		}))
	);

	onMount(() => {
		versionId = history.headRevisionId;
		void load();
	});

	async function load() {
		request += 1;
		const current = request;
		loading = true;
		failure = null;
		outline = null;
		const loaded = await loadArticleVersion(history.articleId, versionId);
		if (current !== request) return;
		loading = false;
		if (!loaded.ok) {
			failure = describeRecordFailure(loaded.failure);
			return;
		}
		language = loaded.value.language;
		supported = isSupportedSchema(loaded.value.document);
		if (supported) await show(loaded.value.document, current);
	}

	async function show(document: ArticleDocument, current: number) {
		const items = buildDocumentOutline(document);
		media = {};
		outline = items;
		const resolved = await resolveDocumentMedia(fetch, document);
		if (current !== request) return;
		media = resolved;
		onmedia(listOutlineMedia(items.content), resolved);
	}

	function showNeighbour(step: number) {
		const neighbour = history.versions.at(position + step);
		if (neighbour === undefined) return;
		versionId = neighbour.id;
		void load();
	}
</script>

<div class="version">
	<div class="picker">
		<SelectField
			label={m.console_redaction_version()}
			{options}
			bind:value={versionId}
			onchange={() => void load()}
		/>
		<div class="neighbours">
			<Button disabled={position >= history.versions.length - 1} onclick={() => showNeighbour(1)}>
				{m.console_redaction_version_older()}
			</Button>
			<Button disabled={position <= 0} onclick={() => showNeighbour(-1)}>
				{m.console_redaction_version_newer()}
			</Button>
		</div>
	</div>

	{#if loading}
		<p class="status" role="status">{m.console_redaction_version_loading()}</p>
	{:else if failure}
		<LoadFailure
			title={m.console_redaction_version_failed()}
			message={failure}
			onretry={() => void load()}
		/>
	{:else if !supported}
		<Notice title={m.console_redaction_version_unsupported()}>
			{m.console_redaction_problem_unsupported()}
		</Notice>
	{:else if outline && elements && version}
		{@const picked = formatVersionTime(version.createdAt)}
		<div class="outline">
			<ElementOutline
				items={outline.content}
				{elements}
				{language}
				{resolveMedia}
				label={m.console_redaction_elements_label()}
				ontoggle={(item: OutlineItem) => ontoggle(item, picked)}
			/>
			{#if outline.sources.length > 0}
				<h5>{m.reader_references()}</h5>
				<ElementOutline
					items={outline.sources}
					{elements}
					language=""
					{resolveMedia}
					label={m.reader_references()}
					ontoggle={(item: OutlineItem) => ontoggle(item, picked)}
				/>
			{/if}
		</div>
	{/if}
</div>

<style>
	.version,
	.outline {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	.picker {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-3);
	}

	.picker > :global(.field) {
		flex: 1 1 var(--size-drawer);
		max-inline-size: 100%;
	}

	.neighbours {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.status {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.outline {
		padding: var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
	}

	h5 {
		margin-block-start: var(--space-3);
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}
</style>

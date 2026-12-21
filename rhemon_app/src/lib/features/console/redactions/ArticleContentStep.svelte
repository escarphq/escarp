<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import ArticleAddressText from '#lib/features/articles/ArticleAddressText.svelte';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import { createMediaResolver, type DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleHistory } from './article-history.ts';
	import ChoiceOption from './ChoiceOption.svelte';
	import { describeVersion, formatVersionTime } from './format.ts';
	import type { OutlineItem } from './outline.ts';
	import SelectedElements from './SelectedElements.svelte';
	import {
		toggleElement,
		toggleMember,
		type ArticleSelection,
		type ElementMode,
		type VersionScope
	} from './selection.svelte.ts';
	import StepSection from './StepSection.svelte';
	import type { SelectionProblem } from './validation.ts';
	import VersionContent from './VersionContent.svelte';

	interface Props {
		history: ArticleHistory;
		selection: ArticleSelection;
		problem: SelectionProblem | null;
		canRemoveMedia: boolean;
	}

	let { history, selection, problem, canRemoveMedia }: Props = $props();

	const id = $props.id();

	const MODES: readonly { value: ElementMode; label: () => string; hint: () => string }[] = [
		{
			value: 'parts',
			label: m.console_redaction_mode_parts,
			hint: m.console_redaction_mode_parts_hint
		},
		{
			value: 'everything',
			label: m.console_redaction_mode_everything,
			hint: m.console_redaction_mode_everything_hint
		},
		{
			value: 'none',
			label: m.console_redaction_mode_none,
			hint: m.console_redaction_mode_none_hint
		}
	];
	const SCOPES: readonly { value: VersionScope; label: () => string; hint: () => string }[] = [
		{
			value: 'every',
			label: m.console_redaction_scope_every,
			hint: m.console_redaction_scope_every_hint
		},
		{
			value: 'earlier',
			label: m.console_redaction_scope_earlier,
			hint: m.console_redaction_scope_earlier_hint
		},
		{
			value: 'chosen',
			label: m.console_redaction_scope_chosen,
			hint: m.console_redaction_scope_chosen_hint
		}
	];

	let figures = $state.raw<ReadonlyMap<string, string>>(new Map());
	let media = $state.raw<DocumentMedia>({});

	const resolveMedia = $derived(createMediaResolver(media));
	const hasEarlierVersions = $derived(history.versions.length > 1);
	const summaries = $derived(
		history.versions.filter(({ summary, summaryRemoved }) => summary !== '' && !summaryRemoved)
	);
	const scopes = $derived(
		SCOPES.filter(({ value }) => value !== 'every' || selection.mode !== 'everything')
	);
	const titleSelected = $derived(
		[...selection.elements.values()].some((element) => element.kind === 'title')
	);

	function chooseMode(mode: ElementMode) {
		selection.mode = mode;
		if (mode !== 'everything') return;
		if (selection.scope === 'every') selection.scope = null;
		selection.versions.delete(history.headRevisionId);
	}

	function collectMedia(items: readonly OutlineItem[], resolved: DocumentMedia) {
		const entries = items.map((item): [string, string] => [item.mediaId ?? '', item.text]);
		figures = new Map([...figures, ...entries]);
		media = { ...media, ...resolved };
	}
</script>

<p class="subject">
	<a
		href={resolveArticlePath({ slug: history.articleId })}
		target="_blank"
		rel="noopener"
		lang={isTitleMissing(history.title) ? undefined : history.language || undefined}
	>
		{displayArticleTitle(history.title)}
	</a>
	<span>{m.console_redaction_version_count({ count: history.versions.length })}</span>
</p>

<div class="sections">
	<StepSection title={m.console_redaction_content_title()}>
		<fieldset>
			<legend class="visually-hidden">{m.console_redaction_content_title()}</legend>
			{#each MODES as mode (mode.value)}
				<ChoiceOption
					type="radio"
					name="{id}-mode"
					checked={selection.mode === mode.value}
					disabled={mode.value === 'everything' && !hasEarlierVersions}
					hint={mode.hint()}
					onchange={() => chooseMode(mode.value)}
				>
					{mode.label()}
				</ChoiceOption>
			{/each}
		</fieldset>
		{#if selection.mode === 'parts'}
			<VersionContent
				{history}
				elements={selection.elements}
				ontoggle={(item: OutlineItem, version: string) =>
					toggleElement(selection.elements, item, version)}
				onmedia={collectMedia}
			/>
		{/if}
	</StepSection>

	{#if selection.mode === 'parts' && selection.elements.size > 0}
		<StepSection title={m.console_redaction_selected_title({ count: selection.elements.size })}>
			<SelectedElements
				elements={selection.elements}
				language={history.language}
				onremove={(elementId: string) => selection.elements.delete(elementId)}
			/>
		</StepSection>
	{/if}

	{#if selection.removesText}
		<StepSection
			title={m.console_redaction_scope_title()}
			description={m.console_redaction_scope_description()}
		>
			{#if titleSelected}
				<p class="note">{m.console_redaction_title_note()}</p>
			{/if}
			<fieldset aria-describedby={problem?.field === 'scope' ? `${id}-scope-error` : undefined}>
				<legend class="visually-hidden">{m.console_redaction_scope_title()}</legend>
				{#each scopes as scope (scope.value)}
					<ChoiceOption
						type="radio"
						name="{id}-scope"
						checked={selection.scope === scope.value}
						disabled={scope.value === 'earlier' && !hasEarlierVersions}
						hint={scope.hint()}
						onchange={() => (selection.scope = scope.value)}
					>
						{scope.label()}
					</ChoiceOption>
				{/each}
			</fieldset>
			{#if problem?.field === 'scope'}
				<p id="{id}-scope-error" class="error" role="alert">{problem.message}</p>
			{/if}
			{#if selection.scope === 'chosen'}
				<fieldset class="scrollable">
					<legend class="visually-hidden">{m.console_redaction_versions()}</legend>
					{#each history.versions as version (version.id)}
						{@const blocked =
							selection.mode === 'everything' && version.id === history.headRevisionId}
						<ChoiceOption
							checked={selection.versions.has(version.id)}
							disabled={blocked}
							hint={blocked ? m.console_redaction_everything_current_hint() : undefined}
							onchange={() => toggleMember(selection.versions, version.id)}
						>
							{describeVersion(version, history.headRevisionId)}
						</ChoiceOption>
					{/each}
				</fieldset>
				{#if problem?.field === 'versions'}
					<p class="error" role="alert">{problem.message}</p>
				{/if}
			{/if}
		</StepSection>
	{/if}

	{#if summaries.length > 0}
		<StepSection
			title={m.console_redaction_summaries_title()}
			description={m.console_redaction_summaries_description()}
		>
			<fieldset class="scrollable">
				<legend class="visually-hidden">{m.console_redaction_summaries_title()}</legend>
				{#each summaries as version (version.id)}
					<ChoiceOption
						checked={selection.summaries.has(version.id)}
						hint={describeVersion(version, history.headRevisionId)}
						onchange={() => toggleMember(selection.summaries, version.id)}
					>
						<bdi lang="">{version.summary}</bdi>
					</ChoiceOption>
				{/each}
			</fieldset>
		</StepSection>
	{/if}

	{#if history.addresses.length > 0}
		<StepSection
			title={m.console_redaction_addresses_title()}
			description={m.console_redaction_addresses_description()}
		>
			<fieldset>
				<legend class="visually-hidden">{m.console_redaction_addresses_title()}</legend>
				{#each history.addresses as address (address.id)}
					<ChoiceOption
						checked={selection.addresses.has(address.id)}
						onchange={() => toggleMember(selection.addresses, address.id)}
					>
						<ArticleAddressText {address} />
					</ChoiceOption>
				{/each}
			</fieldset>
		</StepSection>
	{/if}

	{#if history.reasons.length > 0}
		<StepSection title={m.console_redaction_reasons_title()}>
			<fieldset>
				<legend class="visually-hidden">{m.console_redaction_reasons_title()}</legend>
				{#each history.reasons as reason (reason.id)}
					<ChoiceOption
						checked={selection.reasons.has(reason.id)}
						hint={formatVersionTime(reason.createdAt)}
						onchange={() => toggleMember(selection.reasons, reason.id)}
					>
						<bdi lang="">{reason.reason}</bdi>
					</ChoiceOption>
				{/each}
			</fieldset>
		</StepSection>
	{/if}

	{#if canRemoveMedia && figures.size > 0}
		<StepSection
			title={m.console_redaction_media_title()}
			description={m.console_redaction_media_description()}
		>
			<fieldset>
				<legend class="visually-hidden">{m.console_redaction_media_title()}</legend>
				{#each figures as [mediaId, text] (mediaId)}
					{@const image = resolveMedia(mediaId)}
					<ChoiceOption
						checked={selection.media.has(mediaId)}
						onchange={() => toggleMember(selection.media, mediaId)}
					>
						{text || m.console_redaction_figure_without_text()}
						{#if image}
							<img
								src={image.src}
								width={image.width}
								height={image.height}
								alt=""
								loading="lazy"
							/>
						{/if}
					</ChoiceOption>
				{/each}
			</fieldset>
		</StepSection>
	{/if}
</div>

{#if problem?.field === 'selection'}
	<p class="error" role="alert">{problem.message}</p>
{/if}

<style>
	.subject {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	.subject span {
		color: var(--color-text-muted);
	}

	.sections {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-6);
	}

	fieldset {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	.scrollable {
		max-block-size: var(--size-drawer);
		padding: var(--space-2) var(--space-3);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		overflow-y: auto;
	}

	.note {
		max-inline-size: var(--measure-reading);
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-warning);
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}

	img {
		inline-size: auto;
		max-inline-size: 100%;
		block-size: var(--size-thumbnail);
		margin-block-start: var(--space-1);
		border-radius: var(--radius-sm);
		object-fit: contain;
		object-position: left;
	}
</style>

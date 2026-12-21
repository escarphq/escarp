<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveArticlePath, resolveRevisionPath } from '#lib/features/articles/address.ts';
	import ArticleAddressText from '#lib/features/articles/ArticleAddressText.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleDryRun } from './api.ts';
	import type { ArticleHistory } from './article-history.ts';
	import { describeRevisionEffects, hasDifferentWordings, type RevisionEffect } from './effect.ts';
	import { describeVersion, formatVersionTime } from './format.ts';
	import MediaChoices from './MediaChoices.svelte';
	import OpenCopiesNotice from './OpenCopiesNotice.svelte';
	import type { OutlineItem } from './outline.ts';
	import type { ArticleTargets } from './request.ts';
	import SelectedElements from './SelectedElements.svelte';
	import {
		toggleElement,
		type ArticleSelection,
		type SelectedElement
	} from './selection.svelte.ts';
	import StepSection from './StepSection.svelte';
	import VersionExcerpt from './VersionExcerpt.svelte';

	interface Props {
		effect: ArticleDryRun;
		targets: ArticleTargets;
		history: ArticleHistory;
		selection: ArticleSelection;
		canRemoveMedia: boolean;
		onadjust: () => void;
	}

	let { effect, targets, history, selection, canRemoveMedia, onadjust }: Props = $props();

	const versionsById = $derived(new Map(history.versions.map((version) => [version.id, version])));
	const effects = $derived(describeRevisionEffects(effect, targets));
	const removed = $derived(effects.filter(({ kind }) => kind === 'removed'));
	const stillContaining = $derived(effects.filter(({ kind }) => kind === 'still-contains'));
	const currentKeeps = $derived(
		effect.headKeepsTarget || effects.some(({ kind }) => kind === 'keeps-content')
	);
	const removedSummaries = $derived(effects.filter(({ removesSummary }) => removesSummary));
	const remainingSummaries = $derived(
		effects.flatMap(({ id, keepsSummary }) => {
			const version = versionsById.get(id);
			return keepsSummary && version ? [version] : [];
		})
	);
	const remainingMedia = $derived(effect.mediaIds.filter((id) => !targets.media.includes(id)));
	const sameSlugAddresses = $derived(
		history.addresses.filter(({ id }) => effect.sameSlugAddresses.includes(id))
	);
	const selectedElements = $derived<ReadonlyMap<string, SelectedElement>>(
		targets.elements === 'all' || targets.elements === null ? new Map() : selection.elements
	);

	function describeEffectVersion({ id, createdAt }: Pick<RevisionEffect, 'id' | 'createdAt'>) {
		const version = versionsById.get(id);
		return version
			? describeVersion(version, history.headRevisionId)
			: formatVersionTime(createdAt);
	}

	function describeRevision(revisionId: string): string {
		const revision = effects.find(({ id }) => id === revisionId);
		return revision ? describeEffectVersion(revision) : revisionId;
	}

	function addElement(item: OutlineItem, revisionId: string, version: string) {
		if (selection.scope === 'chosen') selection.versions.add(revisionId);
		if (!selection.elements.has(item.id)) toggleElement(selection.elements, item, version);
		onadjust();
	}

	function addMedia(mediaId: string) {
		selection.media.add(mediaId);
		onadjust();
	}

	function addAddress(addressId: string) {
		selection.addresses.add(addressId);
		onadjust();
	}
</script>

{#snippet versionLink(entry: Pick<RevisionEffect, 'id' | 'createdAt'>)}
	<a
		href={resolveRevisionPath({ slug: history.articleId }, entry.id)}
		target="_blank"
		rel="noopener"
	>
		{describeEffectVersion(entry)}
	</a>
{/snippet}

<StepSection title={m.console_redaction_effect_title()}>
	<ul class="effects">
		{#if removed.length > 0}
			<li>
				<p>
					{targets.elements === 'all'
						? m.console_redaction_effect_everything({ count: removed.length })
						: m.console_redaction_effect_versions({ count: removed.length })}
				</p>
				<details open={removed.length === 1}>
					<summary>{m.console_redaction_effect_show_versions()}</summary>
					<ul class="versions">
						{#each removed as entry (entry.id)}
							<li>
								{@render versionLink(entry)}
								{#if entry.elementIds.length > 0}
									<VersionExcerpt
										articleId={history.articleId}
										revisionId={entry.id}
										elementIds={entry.elementIds}
										context={describeEffectVersion(entry)}
									/>
								{/if}
							</li>
						{/each}
					</ul>
				</details>
			</li>
		{/if}
		{#if removedSummaries.length > 0}
			<li>{m.console_redaction_effect_summaries({ count: removedSummaries.length })}</li>
		{/if}
		{#if targets.addresses.length > 0}
			<li>{m.console_redaction_effect_addresses({ count: targets.addresses.length })}</li>
		{/if}
		{#if targets.addressChangeReasons.length > 0}
			<li>
				{m.console_redaction_effect_reasons({ count: targets.addressChangeReasons.length })}
			</li>
		{/if}
		{#if targets.media.length > 0}
			<li>{m.console_redaction_effect_media({ count: targets.media.length })}</li>
		{/if}
		{#if effect.impliedSources.length > 0}
			<li>{m.console_redaction_effect_sources({ count: effect.impliedSources.length })}</li>
		{/if}
		{#if effect.drafts.drafts > 0}
			<li>{m.console_redaction_effect_drafts({ count: effect.drafts.drafts })}</li>
		{/if}
		{#if effect.drafts.unparseable > 0}
			<li>
				{m.console_redaction_effect_unparseable_drafts({ count: effect.drafts.unparseable })}
			</li>
		{/if}
	</ul>
	{#if selectedElements.size > 0}
		<details>
			<summary>{m.console_redaction_selected_title({ count: selectedElements.size })}</summary>
			<SelectedElements elements={selectedElements} language={history.language} />
		</details>
	{/if}
</StepSection>

<div class="notices">
	{#if currentKeeps}
		<Notice tone="danger" title={m.console_redaction_current_keeps_title()}>
			{m.console_redaction_current_keeps_text()}
		</Notice>
	{/if}
	{#if stillContaining.length > 0}
		<Notice
			tone="danger"
			title={m.console_redaction_still_contains_title({ count: stillContaining.length })}
		>
			<p>{m.console_redaction_still_contains_text()}</p>
			<ul class="versions">
				{#each stillContaining as entry (entry.id)}
					<li>{@render versionLink(entry)}</li>
				{/each}
			</ul>
		</Notice>
	{/if}
	{#if effect.renamedElements.length > 0}
		<Notice
			tone="danger"
			title={m.console_redaction_renamed_title({ count: effect.renamedElements.length })}
		>
			<p>{m.console_redaction_renamed_text()}</p>
			<ul class="versions">
				{#each effect.renamedElements as renamed (`${renamed.revisionId}:${renamed.elementId}`)}
					{@const label = describeRevision(renamed.revisionId)}
					<li>
						<span>{label}</span>
						<VersionExcerpt
							articleId={history.articleId}
							revisionId={renamed.revisionId}
							elementIds={[renamed.elementId]}
							context={label}
							onadd={(item: OutlineItem) => addElement(item, renamed.revisionId, label)}
						/>
					</li>
				{/each}
			</ul>
		</Notice>
	{/if}
	{#if hasDifferentWordings(effect)}
		<Notice title={m.console_redaction_wordings_title()}>
			{m.console_redaction_wordings_text()}
		</Notice>
	{/if}
	{#if sameSlugAddresses.length > 0}
		<Notice title={m.console_redaction_same_slug_title()}>
			<p>{m.console_redaction_same_slug_text()}</p>
			<ul class="versions">
				{#each sameSlugAddresses as address (address.id)}
					<li>
						<ArticleAddressText {address} />
						<Button onclick={() => addAddress(address.id)}>
							{m.console_redaction_add_address()}
						</Button>
					</li>
				{/each}
			</ul>
		</Notice>
	{/if}
	{#if remainingMedia.length > 0}
		<Notice title={m.console_redaction_media_stays_title({ count: remainingMedia.length })}>
			<p>
				{canRemoveMedia
					? m.console_redaction_media_stays_text()
					: m.console_redaction_media_stays_no_permission()}
			</p>
			<MediaChoices mediaIds={remainingMedia} onadd={canRemoveMedia ? addMedia : undefined} />
		</Notice>
	{/if}
	<OpenCopiesNotice copies={effect.openCopies} />
	{#if effect.translationsToReview.length > 0}
		<Notice
			title={m.console_redaction_translations_title({
				count: effect.translationsToReview.length
			})}
		>
			<p>{m.console_redaction_translations_text()}</p>
			<ul class="versions">
				{#each effect.translationsToReview as translation (translation.articleId)}
					<li>
						<a
							href={resolveArticlePath({ slug: translation.articleId })}
							target="_blank"
							rel="noopener"
						>
							{m.console_redaction_copy_article({ id: translation.articleId })}
						</a>
						{#if translation.sourceRevisionId !== null && !translation.sourceRevisionSelected}
							<span>{m.console_redaction_translation_source_stays()}</span>
						{/if}
					</li>
				{/each}
			</ul>
		</Notice>
	{/if}
	{#if remainingSummaries.length > 0}
		<Notice title={m.console_redaction_summaries_stay_title({ count: remainingSummaries.length })}>
			<p>{m.console_redaction_summaries_stay_text()}</p>
			<details>
				<summary>{m.console_redaction_summaries_stay_show()}</summary>
				<ul class="versions">
					{#each remainingSummaries as version (version.id)}
						<li>
							<bdi lang="">{version.summary}</bdi>
							<span>{describeVersion(version, history.headRevisionId)}</span>
						</li>
					{/each}
				</ul>
			</details>
		</Notice>
	{/if}
</div>

<style>
	.effects {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-5);
	}

	.versions {
		display: grid;
		gap: var(--space-2);
		margin: var(--space-2) 0 0;
		padding: 0;
		list-style: none;
	}

	.versions li {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	.notices {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	summary {
		color: var(--color-accent);
		font-size: var(--font-size-sm);
		cursor: pointer;
	}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import {
		createMediaResolver,
		resolveDocumentMedia,
		type DocumentMedia
	} from '#lib/features/media/document-media.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ChoiceOption from './ChoiceOption.svelte';
	import ElementOutline from './ElementOutline.svelte';
	import { buildDocumentOutline, type OutlineItem } from './outline.ts';
	import SelectedElements from './SelectedElements.svelte';
	import { toggleElement, type ElementMode } from './selection.svelte.ts';
	import StepSection from './StepSection.svelte';
	import type { ProfileSubject } from './subject.ts';
	import type { SelectionProblem } from './validation.ts';

	interface Props {
		subject: ProfileSubject;
		problem: SelectionProblem | null;
	}

	let { subject, problem }: Props = $props();

	const id = $props.id();

	let media = $state.raw<DocumentMedia>({});

	const { profile, selection } = $derived(subject);
	const page = $derived(subject.document.status === 'published' ? subject.document : null);
	const outline = $derived(page === null ? null : buildDocumentOutline(page.document));
	const resolveMedia = $derived(createMediaResolver(media));
	const modes = $derived<{ value: ElementMode; label: string; hint?: string }[]>([
		{ value: 'none', label: m.console_redaction_profile_mode_none() },
		...(page === null
			? []
			: [{ value: 'parts' as const, label: m.console_redaction_profile_mode_parts() }]),
		{
			value: 'everything',
			label: m.console_redaction_profile_mode_everything(),
			hint: page === null ? m.console_redaction_profile_private_hint() : undefined
		}
	]);

	onMount(async () => {
		if (page !== null) media = await resolveDocumentMedia(fetch, page.document);
	});
</script>

<p class="subject">
	{m.console_redaction_profile_of()}
	<ProfileLink username={profile.username} />
</p>

<div class="sections">
	<StepSection
		title={m.console_redaction_profile_texts_title()}
		description={m.console_redaction_profile_texts_description()}
	>
		<fieldset>
			<legend class="visually-hidden">{m.console_redaction_profile_texts_title()}</legend>
			<ChoiceOption
				checked={selection.displayName}
				onchange={() => (selection.displayName = !selection.displayName)}
			>
				<span class="kind">{m.console_redaction_profile_display_name()}</span>
				<bdi class="text">{profile.displayName}</bdi>
			</ChoiceOption>
			<ChoiceOption
				checked={selection.biography}
				disabled={profile.biography === '' && !selection.biography}
				onchange={() => (selection.biography = !selection.biography)}
			>
				<span class="kind">{m.console_redaction_profile_biography()}</span>
				<bdi class="text" lang="">{profile.biography || m.console_redaction_no_text()}</bdi>
			</ChoiceOption>
		</fieldset>
	</StepSection>

	<StepSection
		title={m.console_redaction_profile_page_title()}
		description={page === null
			? m.console_redaction_profile_page_missing()
			: m.console_redaction_profile_page_description()}
	>
		<fieldset>
			<legend class="visually-hidden">{m.console_redaction_profile_page_title()}</legend>
			{#each modes as mode (mode.value)}
				<ChoiceOption
					type="radio"
					name="{id}-mode"
					checked={selection.mode === mode.value}
					hint={mode.hint}
					onchange={() => (selection.mode = mode.value)}
				>
					{mode.label}
				</ChoiceOption>
			{/each}
		</fieldset>
		{#if selection.mode === 'parts' && outline && page}
			<div class="outline">
				<ElementOutline
					items={outline.content}
					elements={selection.elements}
					language={page.language}
					{resolveMedia}
					label={m.console_redaction_elements_label()}
					ontoggle={(item: OutlineItem) => toggleElement(selection.elements, item, null)}
				/>
				{#if outline.sources.length > 0}
					<h5>{m.reader_references()}</h5>
					<ElementOutline
						items={outline.sources}
						elements={selection.elements}
						language=""
						{resolveMedia}
						label={m.reader_references()}
						ontoggle={(item: OutlineItem) => toggleElement(selection.elements, item, null)}
					/>
				{/if}
			</div>
			{#if selection.elements.size > 0}
				<h5>{m.console_redaction_selected_title({ count: selection.elements.size })}</h5>
				<SelectedElements
					elements={selection.elements}
					language={page.language}
					onremove={(elementId: string) => selection.elements.delete(elementId)}
				/>
			{/if}
		{/if}
		{#if page !== null}
			<ChoiceOption
				checked={selection.withdrawDocument}
				hint={m.console_redaction_profile_withdraw_hint()}
				onchange={() => (selection.withdrawDocument = !selection.withdrawDocument)}
			>
				{m.console_redaction_profile_withdraw()}
			</ChoiceOption>
		{/if}
	</StepSection>
</div>

{#if problem}
	<p class="error" role="alert">{problem.message}</p>
{/if}

<style>
	.subject {
		overflow-wrap: anywhere;
	}

	.sections,
	.outline {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-6);
	}

	.outline {
		gap: var(--space-3);
		padding: var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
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

	h5 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	.kind {
		display: block;
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.text {
		display: block;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}
</style>

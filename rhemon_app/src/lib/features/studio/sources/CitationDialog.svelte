<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import { MAX_LOCATOR_LENGTH } from '#lib/features/documents/limits.ts';
	import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
	import type { CslItem, SourceId } from '#lib/features/documents/types.ts';
	import { listSourceEntries } from '../panels/assets/assets.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { findSelectedCitation } from '../text/citation-marks.ts';
	import type { TextEditor } from '../text/text-editor.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import DialogField from '../ui/DialogField.svelte';
	import { createSourceItem } from './source-form.ts';
	import SourceFields from './SourceFields.svelte';
	import { canAddSource, describeSourceLimit } from './studio-sources.svelte.ts';

	interface Props {
		textEditor: TextEditor;
		onclose: () => void;
	}

	const FILTER_FROM = 8;

	let { textEditor, onclose }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;
	const formId = $props.id();

	const selected = untrack(() => findSelectedCitation(textEditor.state)?.data);
	const chosen = new SvelteSet<SourceId>(untrack(() => selected?.sources ?? []));

	const sources = $derived(
		listSourceEntries(editor.document, editor.tree).filter(
			({ id }) => findCitableSource(editor.document, id) !== undefined || chosen.has(id)
		)
	);
	const addable = $derived(canAddSource(editor.store.committedDocument));

	let dialog: HTMLDialogElement | undefined = $state();
	let creating = $state(untrack(() => sources.length === 0 && addable));
	let filter = $state('');
	let locator = $state(untrack(() => selected?.locator ?? ''));
	let problem = $state<string | undefined>();

	const newItem = createSourceItem('webpage', new Date());

	const listed = $derived.by(() => {
		const wanted = filter.trim().toLocaleLowerCase();
		if (wanted === '') return sources;
		return sources.filter(
			({ id, citation }) => chosen.has(id) || citation.toLocaleLowerCase().includes(wanted)
		);
	});

	function toggle(id: SourceId, checked: boolean) {
		problem = undefined;
		if (checked) chosen.add(id);
		else chosen.delete(id);
	}

	function cite() {
		if (chosen.size === 0) {
			problem = m.simple_citation_none_chosen();
			return;
		}
		const choice = { sources: [...chosen], locator: collapseControlCharacters(locator) };
		dialog?.close();
		session.sources.cite(textEditor, choice);
	}

	function createSource(item: CslItem) {
		const id = session.sources.saveSource(undefined, item);
		if (id === undefined) {
			problem = session.sources.problem ?? m.simple_source_not_saved();
			return;
		}
		problem = undefined;
		chosen.add(id);
		cite();
	}

	function remove() {
		dialog?.close();
		session.sources.removeCitation(textEditor);
	}
</script>

<Dialog
	bind:element={dialog}
	title={selected ? m.simple_citation_edit_title() : m.simple_citation_insert_title()}
	width="32rem"
	{onclose}
>
	{#if creating}
		<p class="note">{m.simple_citation_new_note()}</p>
		<SourceFields id={formId} item={newItem} onsave={createSource} />
	{:else}
		<form
			id={formId}
			class="choice"
			onsubmit={(event) => {
				event.preventDefault();
				cite();
			}}
		>
			{#if sources.length > FILTER_FROM}
				<DialogField label={m.simple_citation_filter()} type="search" bind:value={filter} />
			{/if}
			<fieldset>
				<legend>{m.simple_citation_choose()}</legend>
				<ul class="sources">
					{#each listed as source (source.id)}
						<li>
							<label class="source">
								<input
									type="checkbox"
									checked={chosen.has(source.id)}
									onchange={(event) => toggle(source.id, event.currentTarget.checked)}
								/>
								<span class="number">{source.number ?? '–'}</span>
								<span class="text">
									<span class="title">{source.title}</span>
									{#if source.byline !== ''}<span class="byline">{source.byline}</span>{/if}
								</span>
							</label>
						</li>
					{:else}
						<li class="note">{m.simple_citation_no_match()}</li>
					{/each}
				</ul>
			</fieldset>
			<DialogField
				label={m.simple_citation_locator()}
				hint={m.simple_citation_locator_hint()}
				maxlength={MAX_LOCATOR_LENGTH}
				bind:value={locator}
			/>
		</form>
		<div>
			<ActionButton
				disabled={!addable}
				title={addable ? undefined : describeSourceLimit()}
				onclick={() => (creating = true)}
			>
				{m.simple_citation_new()}
			</ActionButton>
		</div>
	{/if}
	{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
	{#snippet actions()}
		{#if selected && !creating}
			<ActionButton onclick={remove}>{m.simple_citation_remove()}</ActionButton>
		{/if}
		{#if creating && sources.length > 0}
			<ActionButton onclick={() => (creating = false)}>{m.studio_action_back()}</ActionButton>
		{:else}
			<ActionButton onclick={() => dialog?.close()}>{m.studio_action_cancel()}</ActionButton>
		{/if}
		<ActionButton type="submit" form={formId} primary>
			{selected ? m.simple_citation_update() : m.simple_citation_insert()}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	.choice {
		display: grid;
		gap: var(--studio-gap-5);
	}

	fieldset {
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: 0;
	}

	legend {
		margin-block-end: var(--studio-gap-3);
		padding: 0;
		color: var(--studio-text-muted);
	}

	.sources {
		display: grid;
		max-block-size: 16rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
		scrollbar-width: thin;
	}

	.source {
		display: grid;
		grid-template-columns: auto var(--studio-icon-size) minmax(0, 1fr);
		align-items: baseline;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		overflow-wrap: anywhere;
		cursor: pointer;
	}

	.source:hover {
		background-color: var(--studio-hover);
	}

	.source:has(:focus-visible) {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	input {
		margin: 0;
		accent-color: var(--studio-accent);
	}

	.number {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-variant-numeric: tabular-nums;
		text-align: end;
	}

	.text {
		display: grid;
		gap: var(--studio-gap-1);
	}

	.title {
		color: var(--studio-text);
	}

	.byline,
	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.problem {
		color: var(--studio-danger);
	}
</style>

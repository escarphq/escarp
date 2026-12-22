<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import type { CslItem } from '#lib/features/documents/types.ts';
	import DialogField from '#lib/features/studio/ui/DialogField.svelte';
	import SelectField from '#lib/features/studio/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		applySourceForm,
		findSourceProblems,
		isSourceType,
		listSourceFields,
		MAX_SOURCE_FIELD_LENGTH,
		readSourceForm,
		SOURCE_TYPES,
		type SourceField,
		type SourceProblem,
		type SourceProblems,
		type SourceType
	} from './source-form.ts';

	interface Props {
		id: string;
		item: CslItem;
		onsave: (item: CslItem) => void;
	}

	interface FieldText {
		label: () => string;
		hint?: () => string;
	}

	const SHORT_FIELDS: ReadonlySet<SourceField> = new Set<SourceField>([
		'place',
		'edition',
		'issued',
		'volume',
		'issue',
		'page',
		'doi',
		'isbn',
		'accessed'
	]);

	const DEFAULT_TYPE: SourceType = 'webpage';

	const TYPE_LABELS: Readonly<Record<SourceType, () => string>> = {
		webpage: m.simple_source_type_webpage,
		book: m.simple_source_type_book,
		'article-journal': m.simple_source_type_journal,
		'article-newspaper': m.simple_source_type_newspaper
	};

	const FIELD_TEXTS: Readonly<Record<SourceField, FieldText>> = {
		title: { label: m.simple_source_title },
		authors: { label: m.simple_source_authors, hint: m.simple_source_authors_hint },
		container: { label: m.simple_source_container },
		publisher: { label: m.simple_source_publisher },
		place: { label: m.simple_source_place },
		edition: { label: m.simple_source_edition },
		issued: { label: m.simple_source_issued, hint: m.simple_source_date_hint },
		volume: { label: m.simple_source_volume },
		issue: { label: m.simple_source_issue },
		page: { label: m.simple_source_page },
		url: { label: m.simple_source_url },
		doi: { label: m.simple_source_doi },
		isbn: { label: m.simple_source_isbn },
		accessed: { label: m.simple_source_accessed, hint: m.simple_source_date_hint }
	};

	const CONTAINER_LABELS: Readonly<Partial<Record<SourceType, () => string>>> = {
		webpage: m.simple_source_container_webpage,
		'article-journal': m.simple_source_container_journal,
		'article-newspaper': m.simple_source_container_newspaper
	};

	const PROBLEM_TEXTS: Readonly<Record<SourceProblem, () => string>> = {
		'title-missing': m.simple_source_problem_title,
		'date-invalid': m.simple_source_problem_date,
		'url-invalid': m.simple_source_problem_url,
		'doi-invalid': m.simple_source_problem_doi,
		'isbn-invalid': m.simple_source_problem_isbn,
		'too-large': m.simple_source_problem_size
	};

	let { id, item, onsave }: Props = $props();

	const original = untrack(() => item);

	let form: HTMLFormElement | undefined = $state();
	const originalType = original.type ?? DEFAULT_TYPE;

	let type = $state<string>(originalType);
	let values = $state(readSourceForm(original));
	let problems = $state.raw<SourceProblems>({});

	const typeOptions = $derived([
		...SOURCE_TYPES.map((value) => ({ value, label: TYPE_LABELS[value]() })),
		...(isSourceType(originalType)
			? []
			: [{ value: originalType, label: m.simple_source_type_other() }])
	]);

	function describeLabel(field: SourceField): string {
		const label = field === 'container' && isSourceType(type) ? CONTAINER_LABELS[type] : undefined;
		return (label ?? FIELD_TEXTS[field].label)();
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		problems = findSourceProblems(original, type, values);
		if (Object.keys(problems).length > 0) {
			void tick().then(() => form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
			return;
		}
		onsave(applySourceForm(original, type, values));
	}
</script>

<form {id} bind:this={form} class="fields" novalidate onsubmit={submit}>
	<div>
		<SelectField
			label={m.simple_source_type()}
			options={typeOptions}
			value={type}
			onchange={(next: string) => (type = next)}
		/>
	</div>
	{#each listSourceFields(type) as field, index (field)}
		{@const problem = problems[field]}
		<div class={{ short: SHORT_FIELDS.has(field) }}>
			<DialogField
				label={describeLabel(field)}
				hint={FIELD_TEXTS[field].hint?.()}
				error={problem && PROBLEM_TEXTS[problem]()}
				multiline={field === 'authors'}
				type={field === 'url' ? 'url' : 'text'}
				maxlength={MAX_SOURCE_FIELD_LENGTH}
				autofocus={index === 0}
				oninput={() => {
					if (problem) problems = { ...problems, [field]: undefined };
				}}
				bind:value={values[field]}
			/>
		</div>
	{/each}
</form>

<style>
	.fields {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(100%, 10rem), 1fr));
		align-items: start;
		gap: var(--space-3) var(--space-4);
	}

	.fields > :not(.short) {
		grid-column: 1 / -1;
	}
</style>

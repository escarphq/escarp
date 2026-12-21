<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { listChangeKindOptions } from './kinds.ts';
	import { listLanguageFilterOptions } from './languages.ts';
	import { hasFilter, type ChangeFilter } from './query.ts';

	interface Props {
		filter: ChangeFilter;
		action: string;
	}

	let { filter, action }: Props = $props();

	const languageOptions = $derived(listLanguageFilterOptions());
	const kindOptions = $derived([
		{ value: '', label: m.changes_filter_all_kinds() },
		...listChangeKindOptions()
	]);
</script>

<form class="filters" method="GET" {action} aria-label={m.changes_filter_label()}>
	<SelectField
		name="language"
		label={m.changes_filter_language()}
		options={languageOptions}
		value={filter.language ?? ''}
	/>
	<SelectField
		name="kind"
		label={m.changes_filter_kind()}
		options={kindOptions}
		value={filter.kind ?? ''}
	/>
	<div class="actions">
		<Button type="submit">{m.changes_filter_apply()}</Button>
		{#if hasFilter(filter)}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={action}>{m.changes_filter_reset()}</a>
		{/if}
	</div>
</form>

<style>
	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: end;
		gap: var(--space-3) var(--space-4);
	}

	.filters :global(.field) {
		flex: 1 1 12rem;
		max-inline-size: 18rem;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}
</style>

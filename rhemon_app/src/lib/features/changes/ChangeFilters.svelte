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
		showsBotFilter?: boolean;
	}

	let { filter, action, showsBotFilter = true }: Props = $props();

	const languageOptions = $derived(listLanguageFilterOptions());
	const kindOptions = $derived([
		{ value: '', label: m.changes_filter_all_kinds() },
		...listChangeKindOptions()
	]);
	const botOptions = $derived([
		{ value: '', label: m.changes_filter_bots_show() },
		{ value: 'exclude', label: m.changes_filter_bots_hide() }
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
	{#if showsBotFilter}
		<SelectField
			name="bots"
			label={m.changes_filter_bots()}
			options={botOptions}
			value={filter.bots ?? ''}
		/>
	{/if}
	<div class="actions">
		<Button type="submit" variant="quiet" class="apply">{m.changes_filter_apply()}</Button>
		{#if hasFilter(filter)}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={action}>{m.changes_filter_reset()}</a>
		{/if}
	</div>
</form>

<style>
	.filters {
		--size-control: var(--size-control-sm);

		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}

	.filters :global(.field) {
		flex-direction: row;
		align-items: center;
		gap: var(--space-2);
	}

	.filters :global(.field label) {
		flex: none;
		color: var(--color-text-muted);
		font-weight: var(--font-weight-regular);
	}

	.filters :global(.field select) {
		min-inline-size: 0;
		padding-inline: var(--space-2);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
	}

	.actions :global(.apply) {
		padding-inline: 0;
		border-inline-width: 0;
		color: var(--color-accent);
		font-weight: var(--font-weight-regular);
	}

	.actions :global(.apply:hover) {
		background-color: transparent;
		color: var(--color-accent-hover);
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}

	.actions :global(a) {
		text-decoration: none;
	}

	.actions :global(a:hover) {
		text-decoration: underline;
	}

	@media (width < 48rem) {
		.filters {
			display: grid;
			grid-template-columns: repeat(auto-fit, minmax(min(10rem, 100%), 1fr));
			gap: var(--space-1) var(--space-3);
		}

		.filters :global(.field) {
			flex-direction: column;
			align-items: stretch;
			gap: 0;
		}

		.actions {
			grid-column: 1 / -1;
		}
	}
</style>

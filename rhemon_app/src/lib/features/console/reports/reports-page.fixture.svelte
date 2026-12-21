<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ConsoleShell from '../ConsoleShell.svelte';
	import ReportCaseList from './ReportCaseList.svelte';
	import ReportCasePage from './ReportCasePage.svelte';

	interface Props {
		reference?: string;
		search?: string;
		onsearch?: (search: string) => void;
	}

	let { reference, search = '', onsearch }: Props = $props();

	let chosenSearch = $state<string | null>(null);
	const shownSearch = $derived(chosenSearch ?? search);
</script>

<ConsoleShell>
	{#if reference}
		<ReportCasePage {reference} instanceOrigin="https://rhemon.example" />
	{:else}
		<ReportCaseList
			search={shownSearch}
			onsearch={(next: string) => {
				chosenSearch = next === '' ? '' : `?${next}`;
				onsearch?.(next);
			}}
		/>
	{/if}
</ConsoleShell>
